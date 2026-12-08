"""Changes, warm start and failure of folded features (D13, FR-009)."""

from __future__ import annotations

import dataclasses
import threading

import numpy as np
import pytest

pytestmark = pytest.mark.usefixtures("native_fold_on")


class _SpyNative:
    """Proxy of a NativeModel that records the target names of each build_features call."""

    def __init__(self, native, calls):
        self._native = native
        self._calls = calls

    def __getattr__(self, name):
        return getattr(self._native, name)

    def build_features(self, *args, **kwargs):
        """Call the real method and record the names of the reports."""
        native, reports = self._native.build_features(*args, **kwargs)
        self._calls.append([r["name"] for r in reports])
        return native, reports


class _FailingNative(_SpyNative):
    """Proxy of a NativeModel whose build_features raises."""

    def build_features(self, *args, **kwargs):
        """Raise RuntimeError, as a failed solve does."""
        raise RuntimeError("test failure")


def _spy(model, proxy=_SpyNative):
    """Put a proxy around the native model. Return the list of recorded calls."""
    calls: list = []
    state = model._native
    model._native = dataclasses.replace(state, native=proxy(state.native, calls))
    return calls


def _points(model, n: int = 10_000) -> np.ndarray:
    """Return n random points in the bounding box (seed 0)."""
    box = model.bounding_box
    return np.random.default_rng(0).uniform(box.origin, box.maximum, (n, 3))


@pytest.fixture
def built(case_model):
    """Return the built an_fold model."""
    model = case_model("an_fold", True)
    model.update()
    return model


def _change_c1(model) -> None:
    """Change the c1 parameter of the Fourier limb profile."""
    model["s0"].builder.fold.fold_limb_rotation.c1 += 0.1


def test_profile_change_builds_only_folded_feature(built):
    """A change of c1 makes the folded feature stale. The frame is not built."""
    calls = _spy(built)
    _change_c1(built)
    built.update()
    assert [name for call in calls for name in call] == ["s0"]


def test_fold_weights_change_makes_stale(built):
    """A change of fold_weights through the builder makes the feature stale."""
    calls = _spy(built)
    built.update()
    assert calls == []
    built["s0"].builder.update_build_arguments({"fold_weights": {"fold_orientation": 2.0}})
    built.update()
    assert [name for call in calls for name in call] == ["s0"]


def test_equal_mesh_warm_start(built):
    """A rebuild on an equal mesh starts from the last solution."""
    _change_c1(built)
    built.update()
    assert built["s0"].interpolator.latest_native_report["warm_start"] is True


def test_failed_update_keeps_state(built):
    """A failed update keeps evaluate_model. The next update builds."""
    points = _points(built)
    kept = built.evaluate_model(points)
    _change_c1(built)
    state = built._native
    _spy(built, _FailingNative)
    with pytest.raises(RuntimeError):
        built.update()
    np.testing.assert_array_equal(built.evaluate_model(points), kept)
    built._native = state
    built.update()
    assert built._native is not state


def test_read_during_update(built):
    """Each result of a thread that reads during an update is the old or the new state."""
    points = _points(built)
    old = built.evaluate_model(points)
    _change_c1(built)
    results: list = []
    errors: list = []
    done = threading.Event()

    def reader() -> None:
        try:
            while not done.is_set():
                results.append(built.evaluate_model(points))
        except Exception as error:  # noqa: BLE001
            errors.append(error)

    thread = threading.Thread(target=reader)
    thread.start()
    try:
        built.update()
    finally:
        done.set()
        thread.join()
    new = built.evaluate_model(points)
    assert errors == []
    assert results
    for result in results:
        assert np.array_equal(result, old, equal_nan=True) or np.array_equal(
            result, new, equal_nan=True
        )
