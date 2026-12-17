"""Element and face terms of P1 and P2 rows have the weight w * measure / reference measure.

The measure factor of an element is its volume / the reference volume. The measure factor of
a face is its area / the reference area. The reference volume is the volume of the bounding
box of the nodes / the number of elements. The reference area is the mean area of the faces.
The tests read the row blocks after ``setup_interpolator``. No test solves.
"""

from types import SimpleNamespace

import numpy as np
import pytest
from loop_interpolation import (
    FiniteDifferenceInterpolator,
    P1Interpolator,
    P2Interpolator,
    P2UnstructuredTetMesh,
    StructuredGrid,
    TetMesh,
    UnStructuredTetMesh,
    _native,
)
from loop_interpolation._measure import (
    element_volume_factors,
    face_area_factors,
    reference_volume,
)
from scipy.spatial import Delaunay

W = 0.7


def _set_box(support):
    """Give a mesh the box that the setup diagnostics read."""
    support.origin = np.zeros(3)
    support.step_vector = np.ones(3)
    support.nsteps_cells = np.ones(3, dtype=int)
    return support


def _graded_p1():
    """Delaunay mesh of the unit cube, with small elements near the origin."""
    corners = np.array([[i, j, k] for i in (0, 1) for j in (0, 1) for k in (0, 1)], dtype=float)
    points = np.vstack([np.random.default_rng(1).random((60, 3)) ** 2, corners])
    tets = Delaunay(points)
    return _set_box(UnStructuredTetMesh(tets.points, tets.simplices, tets.neighbors))


def _graded_p2():
    """P2 mesh of the unit cube, with the nodes moved so that the elements differ in size."""
    grid = P2UnstructuredTetMesh(
        origin=np.zeros(3), step_vector=np.full(3, 0.5), nsteps_cells=np.array([2, 2, 2])
    )
    nodes = grid.nodes.copy()
    nodes[:, 0] = nodes[:, 0] ** 2
    nodes[:, 2] = nodes[:, 2] ** 3
    return _set_box(P2UnstructuredTetMesh(nodes, grid.elements, grid.neighbours))


def _factors(support):
    """Return the volume factors and the area factors, from the rule."""
    box = np.prod(support.nodes.max(axis=0) - support.nodes.min(axis=0))
    volume = box / support.n_elements
    area = support.shared_element_size
    return support.element_size / volume, area / area.mean()


@pytest.fixture(params=["p1", "p2"])
def interp(request):
    """A P1 and a P2 interpolator on a graded mesh, with the setup done and no data."""
    support = _graded_p1() if request.param == "p1" else _graded_p2()
    interpolator = (P1Interpolator if request.param == "p1" else P2Interpolator)(support)
    interpolator.setup_interpolator(cgw=0.0)
    return interpolator


@pytest.fixture
def p2():
    """A P2 interpolator on a graded mesh, with the setup done and no data."""
    interpolator = P2Interpolator(_graded_p2())
    interpolator.setup_interpolator(cgw=0.0)
    return interpolator


def _only_weights(interpolator):
    """Return the weights of the only row block of the interpolator."""
    (block,) = interpolator.constraints.values()
    return block["w"]


def test_split_grid_volume_factors_have_mean_one():
    support = TetMesh(origin=np.zeros(3), nsteps=np.array([4, 4, 4]), step_vector=np.ones(3))
    factors = element_volume_factors(support)
    assert np.isclose(factors.mean(), 1.0)
    assert not np.allclose(factors, 1.0)  # the 5 tetrahedra of a cell differ in size
    assert np.allclose(factors, _factors(support)[0])
    assert np.isclose(reference_volume(support), 4**3 / support.n_elements)


@pytest.mark.parametrize("make", [_graded_p1, _graded_p2])
def test_graded_mesh_factors_follow_the_rule(make):
    support = make()
    volume, area = _factors(support)
    assert np.allclose(element_volume_factors(support), volume)
    assert np.allclose(element_volume_factors(support, np.array([3, 1])), volume[[3, 1]])
    assert np.allclose(face_area_factors(support), area)
    assert volume.max() / volume.min() > 3


def _fake_support(sizes, areas, dimension=3):
    box = np.array([[0.0] * dimension, [1.0] * dimension])
    return SimpleNamespace(
        dimension=dimension,
        nodes=box,
        n_elements=len(sizes),
        element_size=np.array(sizes, dtype=float),
        shared_element_size=np.array(areas, dtype=float),
    )


@pytest.mark.parametrize("bad", [0.0, -1.0, np.nan, np.inf])
def test_a_bad_measure_gives_a_value_error_that_names_it(bad):
    with pytest.raises(ValueError, match="element 1"):
        element_volume_factors(_fake_support([0.5, bad], [1.0]))
    with pytest.raises(ValueError, match="face 1"):
        face_area_factors(_fake_support([0.5, 0.5], [1.0, bad]))


def test_the_reference_area_of_a_2d_support_is_the_mean_edge_length():
    support = _fake_support([0.25, 0.25, 0.5], [0.4, 0.2], dimension=2)
    assert np.allclose(face_area_factors(support), np.array([4 / 3, 2 / 3]))


def test_the_mean_area_factor_is_1_on_a_delaunay_mesh_and_on_a_split_grid():
    split = TetMesh(origin=np.zeros(3), nsteps=np.array([4, 4, 4]), step_vector=np.ones(3))
    for support in (_graded_p1(), _graded_p2(), split):
        assert abs(face_area_factors(support).mean() - 1.0) < 1e-12


@pytest.mark.parametrize("scaled", [False, True])
def test_p1_edge_jumps_have_the_weight_w_area_factor(scaled):
    support = _graded_p1()
    interpolator = P1Interpolator(support)
    normal = np.append(support.barycentre[0], [0.0, 0.0, 1.0, 1.0])
    interpolator.set_normal_constraints(normal[None, :])
    interpolator.setup_interpolator(cgw=0.2, use_regularisation_weight_scale=scaled)
    expected = 0.2 * _factors(support)[1]
    if scaled:
        pair = support.shared_element_relationships
        scale = interpolator.regularisation_scale[support.elements]
        expected = (
            expected * 0.5 * (scale[pair[:, 0]].mean(axis=1) + scale[pair[:, 1]].mean(axis=1))
        )
        assert not np.allclose(expected, 0.2 * _factors(support)[1])
    assert np.allclose(interpolator.constraints["edge jump"]["w"], expected)


@pytest.mark.parametrize("weighted", [True, False])
def test_orthogonal_rows_have_the_volume_factor_only_when_element_weighted(interp, weighted):
    support = interp.support
    elements = np.arange(0, support.n_elements, 3)
    interp.add_gradient_orthogonal_constraints(
        support.barycentre[elements],
        np.tile([0.0, 0.0, 1.0], (elements.size, 1)),
        w=W,
        name="frame",
        element_weighted=weighted,
    )
    expected = W * (_factors(support)[0][elements] if weighted else 1.0)
    assert np.allclose(interp.constraints["frame"]["w"], expected)


def test_p2_grad_steepness_rows_have_the_volume_factor(p2):
    interp = p2
    inner = np.all(interp.support.neighbours >= 0, axis=1)
    volume = _factors(interp.support)[0][inner]
    interp.minimise_grad_steepness(w=0.3)
    interp.minimise_grad_steepness(w=0.3, wtfunc=lambda xyz: np.full(xyz.shape[0], 0.4))
    for i in range(6):
        assert np.allclose(interp.constraints[f"gradsteepness_{i}"]["w"], 0.3 * volume)
        # A repeated name gets the suffix `_{n + 1}`, with n the number after the first "_".
        assert np.allclose(interp.constraints[f"gradsteepness_{i}_{i + 1}"]["w"], 0.4 * volume)


def test_p2_edge_jumps_have_the_weight_w_quadrature_weight_area_factor(p2):
    interp = p2
    area = _factors(interp.support)[1]
    _, quadrature = interp.support.get_quadrature_points()
    interp.minimise_edge_jumps(w=0.2)
    interp.minimise_edge_jumps(wtfunc=lambda idc: np.full(idc.shape[0], 0.7))
    for i in range(quadrature.shape[1]):
        weights = interp.constraints[f"shared element jump cp{i}"]["w"]
        assert np.allclose(weights, 0.2 * quadrature[:, i] * area)
        weights = interp.constraints[f"shared element jump cp{i}_0"]["w"]
        assert np.allclose(weights, 0.7 * area)


def _data_at_elements(support, n):
    """Return n barycentres and n data weights."""
    return support.barycentre[:n], np.linspace(0.5, 2.0, n)


def test_p1_tangent_data_rows_have_the_weight_w(interp):
    # one test for P1 and P2: the tangent rows have tpw * data weight, with no element size
    points, weights = _data_at_elements(interp.support, 8)
    tangents = np.tile([1.0, 0.0, 0.0], (8, 1))
    interp.set_tangent_constraints(np.column_stack([points, tangents, weights]))
    interp.setup_interpolator(cgw=0.0, tpw=2.0)
    assert np.allclose(_only_weights(interp), 2.0 * weights)


def test_value_norm_and_gradient_rows_have_the_weight_w(interp):
    points, weights = _data_at_elements(interp.support, 8)
    vectors = np.tile([0.0, 0.6, 0.8], (8, 1))
    interp.set_value_constraints(np.column_stack([points, np.arange(8.0), weights]))
    interp.set_normal_constraints(np.column_stack([points, vectors, weights]))
    interp.set_gradient_constraints(np.column_stack([points, vectors, weights]))
    interp.setup_interpolator(cgw=0.0, cpw=2.0, npw=3.0, gpw=4.0)
    rows = interp.constraints
    assert np.allclose(rows["value"]["w"], 2.0 * weights)
    assert np.allclose(rows["norm"]["w"], 3.0 * np.repeat(weights, 3))
    assert np.allclose(rows["gradient"]["w"], 4.0 * np.tile(weights, 2))


def test_fdi_accepts_element_weighted_and_gives_the_same_rows():
    blocks = []
    for weighted in (True, False):
        grid = StructuredGrid(
            origin=np.zeros(3), nsteps=np.array([6, 6, 6]), step_vector=np.ones(3)
        )
        interpolator = FiniteDifferenceInterpolator(grid)
        interpolator.setup_interpolator(cgw=0.0)
        points = grid.barycentre[::5]
        interpolator.add_gradient_orthogonal_constraints(
            points,
            np.tile([1.0, 0.0, 0.0], (points.shape[0], 1)),
            w=W,
            name="frame",
            element_weighted=weighted,
        )
        blocks.append(interpolator.constraints["frame"])
    assert np.array_equal(blocks[0]["w"], blocks[1]["w"])
    assert (blocks[0]["matrix"] != blocks[1]["matrix"]).nnz == 0


def test_a_fault_frame_on_p1_has_orthogonal_weights_w_volume_factor():
    from LoopStructural.geometry import BoundingBox
    from LoopStructural.modelling.features.builders import GeologicalFeatureBuilder

    class Frame:
        name = "frame"

        def evaluate_gradient(self, points, ignore_regions=False):
            return np.tile([1.0, 0.0, 0.0], (points.shape[0], 1))

    box = BoundingBox(origin=[0, 0, 0], maximum=[1, 1, 1])
    builder = GeologicalFeatureBuilder("PLI", box, nelements=500, name="fault")
    builder.add_orthogonal_feature(Frame(), w=W)
    builder.install_gradient_constraint()
    support = builder.interpolator.support
    weights = builder.interpolator.constraints["frame_orthogonal"]["w"]
    assert np.allclose(weights, W * _factors(support)[0])


class _Problem:
    """A problem that records the kind of each observation."""

    def __init__(self):
        self.kinds = []

    def add_observation(self, kind, **_):
        self.kinds.append(kind)


@pytest.mark.parametrize(
    "extra, kind",
    [((True,), "orthogonal"), ((False,), "tangent"), ((), "tangent")],
    ids=["element_weighted", "not_weighted", "old_3_tuple"],
)
def test_add_extra_rows_sends_the_kind_of_each_orthogonal_entry(extra, kind):
    points = np.array([[0.1, 0.2, 0.3], [0.4, 0.5, 0.6]])
    vectors = np.tile([1.0, 0.0, 0.0], (2, 1))
    interpolator = SimpleNamespace(_native_orthogonal={"f": (points, vectors, 1.0, *extra)})
    problem = _Problem()
    _native._add_extra_rows(problem, interpolator)
    assert problem.kinds == [kind]


def test_the_error_names_the_element_with_a_measure_of_0():
    size = np.ones(10)
    size[7] = 0.0
    support = SimpleNamespace(
        element_size=size,
        n_elements=10,
        dimension=3,
        nodes=np.array([[0.0, 0, 0], [1, 1, 1]]),
    )
    with pytest.raises(ValueError, match="element 7 "):
        element_volume_factors(support, np.array([5, 7]))
