"""Test that the Python geometry objects are views of the Rust objects of `loop_common_core`.

Spec 013, task T040 (plan D10). The tests 1 to 3 must fail until T041 makes the
Python classes views of the Rust classes. Test 4 must pass before and after T041.
"""

import numpy as np
import pytest

import loop_common_core
from LoopStructural.common.geometry import BoundingBox
from LoopStructural.common.geometry._rigid import RigidRotationError, validate_rigid_rotation
from LoopStructural.common.supports._3d_base_structured import BaseStructuredSupport
from LoopStructural.common.supports._3d_structured_grid import StructuredGrid

# Public names (no leading underscore) of the three classes before T041.
BOUNDING_BOX_NAMES = [
    'bb',
    'cell_centres',
    'corners',
    'corners_global',
    'fit',
    'from_dict',
    'get_value',
    'is_inside',
    'length',
    'local_enclosure',
    'local_origin',
    'local_rotation',
    'local_to_world_matrix',
    'matrix',
    'maximum',
    'nelements',
    'node_step_vector',
    'origin',
    'project',
    'project_vectors',
    'regular_grid',
    'reproject',
    'reproject_vectors',
    'scale_by_projection_factor',
    'set_local_transform',
    'step_vector',
    'structured_grid',
    'to_dict',
    'valid',
    'volume',
    'vtk',
    'with_buffer',
    'world_to_local_matrix',
]
BASE_STRUCTURED_SUPPORT_NAMES = [
    'associateInterpolator',
    'barycentre',
    'cell_corner_indexes',
    'check_position',
    'dimension',
    'element_scale',
    'element_size',
    'elements',
    'evaluate_gradient',
    'evaluate_value',
    'get_element_for_location',
    'get_element_gradient_for_location',
    'global_cell_indices',
    'global_index_to_cell_index',
    'global_index_to_node_index',
    'global_node_indices',
    'inside',
    'is_valid',
    'maximum',
    'n_elements',
    'n_nodes',
    'node_indexes_to_position',
    'nodes',
    'nsteps',
    'nsteps_cells',
    'onGeometryChange',
    'origin',
    'position_to_cell_corners',
    'position_to_cell_global_index',
    'position_to_cell_index',
    'position_to_cell_vertices',
    'position_to_dof_coefs',
    'position_to_local_coordinates',
    'rotate',
    'rotation_xy',
    'set_nelements',
    'step_vector',
    'to_dict',
    'trilinear',
    'volume',
    'vtk',
]
STRUCTURED_GRID_NAMES = [
    'associateInterpolator',
    'barycentre',
    'cell_centres',
    'cell_corner_indexes',
    'check_position',
    'dimension',
    'element_scale',
    'element_size',
    'elements',
    'evaluate_gradient',
    'evaluate_value',
    'get_element_for_location',
    'get_element_gradient_for_location',
    'get_elements',
    'get_operators',
    'global_cell_indices',
    'global_index_to_cell_index',
    'global_index_to_node_index',
    'global_node_indices',
    'inside',
    'is_valid',
    'maximum',
    'n_elements',
    'n_nodes',
    'neighbour_global_indexes',
    'node_indexes_to_position',
    'nodes',
    'nsteps',
    'nsteps_cells',
    'onGeometryChange',
    'origin',
    'position_to_cell_corners',
    'position_to_cell_global_index',
    'position_to_cell_index',
    'position_to_cell_vertices',
    'position_to_dof_coefs',
    'position_to_local_coordinates',
    'rotate',
    'rotation_xy',
    'set_nelements',
    'step_vector',
    'to_dict',
    'trilinear',
    'volume',
    'vtk',
]


def _rust_error_text(callable_, *args):
    """Return the text of the ValueError that a Rust call raises."""
    with pytest.raises(ValueError) as info:
        callable_(*args)
    return str(info.value)


def test_bounding_box_matches_rust():
    origin = [-1.5, 2.0, 10.0]
    maximum = [4.0, 7.5, 20.25]
    native = loop_common_core.BoundingBox(origin, maximum)
    box = BoundingBox(origin=np.array(origin), maximum=np.array(maximum))
    np.testing.assert_array_equal(box.origin, np.array(native.origin))
    np.testing.assert_array_equal(box.maximum, np.array(native.maximum))
    # A box with the maximum below the origin must give the text of the Rust error.
    bad_origin = [0.0, 0.0, 0.0]
    bad_maximum = [-1.0, 1.0, 1.0]
    rust_text = _rust_error_text(loop_common_core.BoundingBox, bad_origin, bad_maximum)
    with pytest.raises(ValueError) as info:
        BoundingBox(origin=np.array(bad_origin), maximum=np.array(bad_maximum))
    assert rust_text in str(info.value)


def test_flat_box_still_valid():
    """A flat box (maximum equal to origin on one axis) must stay valid before and after T041."""
    box = BoundingBox(origin=np.zeros(3), maximum=np.array([0.0, 1.0, 1.0]))
    np.testing.assert_array_equal(box.maximum, np.array([0.0, 1.0, 1.0]))


def test_validate_rigid_rotation_matches_rust():
    c, s = np.cos(0.7), np.sin(0.7)
    rotation = np.array([[c, -s, 0.0], [s, c, 0.0], [0.0, 0.0, 1.0]])
    np.testing.assert_allclose(validate_rigid_rotation(rotation, 3), rotation, atol=1e-15)
    reflection = np.diag([1.0, 1.0, -1.0])
    rust_text = _rust_error_text(
        loop_common_core.RigidTransform, [0.0, 0.0, 0.0], reflection.tolist()
    )
    with pytest.raises(RigidRotationError) as info:
        validate_rigid_rotation(reflection, 3)
    assert rust_text in str(info.value)


def test_structured_support_weights_match_rust():
    origin = [1.0, -2.0, 0.5]
    ncells = [4, 5, 6]
    step = [0.5, 0.75, 1.25]
    support = StructuredGrid(
        origin=np.array(origin), nsteps_cells=np.array(ncells), step_vector=np.array(step)
    )
    assert isinstance(support, BaseStructuredSupport)
    native = loop_common_core.StructuredGrid3D(origin, [n + 1 for n in ncells], step)
    rng = np.random.default_rng(40)
    low = np.array(origin)
    high = low + np.array(ncells) * np.array(step)
    points = rng.uniform(low, high, size=(1000, 3))
    corners, inside = support.position_to_cell_corners(points)
    weights = support.position_to_dof_coefs(points)
    assert inside.all()
    for i, point in enumerate(points):
        indices, native_weights = native.trilinear_coeffs(point.tolist())
        assert list(corners[i]) == list(indices)
        np.testing.assert_allclose(weights[i], native_weights, atol=1e-12, rtol=0)
    # The support must hold the Rust grid as its geometry (D10).
    assert isinstance(support._native, loop_common_core.StructuredGrid3D)


def test_public_names_unchanged():
    def public(cls):
        return [name for name in dir(cls) if not name.startswith("_")]

    assert public(BoundingBox) == BOUNDING_BOX_NAMES
    assert public(BaseStructuredSupport) == BASE_STRUCTURED_SUPPORT_NAMES
    assert public(StructuredGrid) == STRUCTURED_GRID_NAMES


def test_public_instance_attributes_exist():
    """Instance attributes set in `__init__` must exist after T041 (not listed by `dir(cls)`)."""
    box = BoundingBox(origin=np.zeros(3), maximum=np.ones(3))
    for name in ['dimensions', 'nsteps', 'name_map']:
        assert hasattr(box, name), name
    grid = StructuredGrid(
        origin=np.zeros(3), nsteps_cells=np.array([2, 2, 2]), step_vector=np.ones(3)
    )
    # The base class is abstract, so the grid stands for both support classes.
    for name in ['type', 'supporttype', 'interpolator', 'regions']:
        assert hasattr(grid, name), name
