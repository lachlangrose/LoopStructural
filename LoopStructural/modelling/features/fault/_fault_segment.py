import numpy as np

from LoopStructural.utils.maths import gradient_from_tetrahedron, regular_tetraherdron_for_points

from ....modelling.features import FeatureType, StructuralFrame
from ....modelling.features.fault._fault_function import (
    BaseFault,
    BaseFault3D,
    FaultDisplacement,
    block_displacement,
)
from ....modelling.features.fault._fault_function_feature import (
    FaultDisplacementFeature,
)
from ....utils import NegativeRegion, PositiveRegion, getLogger, public_api
from ....utils._fault_block import block_kwargs, block_side, check_block, force_side

logger = getLogger(__name__)

# Switch for tests: false gives the old calls, one restoration for each member.
_SHARE_CUT_FRAME_RESTORATION = True
# Bisections that find where a cell step leaves the mask: 2**-30 of the step length.
BOUNDARY_BISECTIONS = 30
# |D| next to the boundary, as a fraction of |D| at the step start, below which D
# tapers to 0 instead of a jump to 0.
BOUNDARY_TAPER = 1e-3



class FaultSegment(StructuralFrame):
    """
    Class for representing a slip event of a fault
    """

    _TRACKED_ATTRIBUTES = StructuralFrame._TRACKED_ATTRIBUTES | {
        "displacement",
        "steps",
        "_faultfunction",
        "fault_offset",
        "splay",
        "abut",
    }

    def __init__(
        self,
        name: str,
        features: list,
        faultfunction=None,
        steps=10,
        displacement=1.0,
        fold=None,
        model=None,
    ):
        """
        A slip event of a fault

        Parameters
        ----------
        faultframe : FaultFrame
            the fault frame defining the faut geometry
        faultfunction : function/lambda function
            optional displacement function for spatially variable fault displacement
        steps : int
            how many integration steps for faults. A frame on one plain grid
            uses one step per grid cell that the slip path crosses (see
            ``_integrate_cells``) and does not use this value.
        kwargs
        """
        StructuralFrame.__init__(self, name=name, features=features, fold=fold, model=model)
        self.type = FeatureType.FAULT
        self.displacement = displacement
        self._faultfunction = BaseFault().fault_displacement
        self.steps = steps
        self.regions = []
        self.faults_enabled = True

        self.builder = None
        self.splay = {}
        self.abut = {}
        self.fault_offset = 0.0

    @property
    def faultfunction(self):
        return self._faultfunction

    @faultfunction.setter
    def faultfunction(self, value):
        if isinstance(value, str) and value == "BaseFault":
            self._faultfunction = BaseFault().fault_displacement
        elif isinstance(value, str) and value == "BaseFault3D":
            self._faultfunction = BaseFault3D().fault_displacement
        elif callable(value):
            self._faultfunction = value
        else:
            raise ValueError("Fault function must be a function or BaseFault")

    @property
    def fault_normal_vector(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_normal_vector

    @property
    def fault_slip_vector(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_slip_vector

    @property
    def fault_strike_vector(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_strike_vector

    @property
    def fault_minor_axis(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_minor_axis

    @property
    def fault_major_axis(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_major_axis
    
    @property
    def fault_intermediate_axis(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_intermediate_axis

    @property
    def fault_centre(self):
        if self.builder is None:
            raise ValueError("Fault builder not set")
        return self.builder.fault_centre

    @property
    def displacementfeature(self):
        return FaultDisplacementFeature(self, self.faultfunction, name=self.name, model=self.model)

    def fault_ellipsoid(self, **kwargs):
        try:
            import pyvista as pv

            # The fault centre is a world point. Do not convert it again.
            pts = self.fault_centre[None, :]
            fault_ellipsoid = pv.PolyData(pts)
            fault_ellipsoid["norm"] = self.fault_normal_vector[None, :]
            fault_ellipsoid['norm'] /= np.linalg.norm(fault_ellipsoid['norm'], axis=1)[:, None]
            geom = pv.ParametricEllipsoid(
                self.fault_minor_axis,
                self.fault_major_axis,
                self.fault_intermediate_axis,
            )
            ellipsoid = fault_ellipsoid.glyph(geom=geom, **kwargs)
            return ellipsoid
        except ImportError:
            logger.error("pyvista not installed")
            return None

    def set_fault_offset(self, offset: float):
        self.fault_offset = offset

    def set_model(self, model):
        """
        Link a geological model to the feature

        Parameters
        ----------
        model - GeologicalModel

        Returns
        -------

        """
        self.model = model

    def set_displacement(self, displacement, scale=True):
        """
        Set the fault displacement to a new value

        Parameters
        ----------
        displacement - double
        scale - boolean

        Returns
        -------

        """
        if scale and self.model is not None:
            self.displacement = displacement / self.model.scale_factor
        elif not scale:
            self.displacement = displacement
        else:
            logger.warning("Displacement not updated")

    def evaluate(self, locations):
        """
        Evaluate which side of fault

        Parameters
        ----------
        locations numpy array
            location to evaluate

        Returns
        -------
            boolean array true if on hanging wall, false if on footwall

        """
        v = self.__getitem__(0).evaluate_value(locations)
        v[~np.isnan(v)] = v[~np.isnan(v)] > 0
        v[np.isnan(v)] = 0
        return v.astype(bool)

    def inside_volume(self, locations, threshold=0.001):
        # v = self.faultframe.evaluate_value(locations)
        v = self.evaluate_displacement(locations) / self.displacement
        v[np.isnan(v)] = 0
        return np.abs(v) > threshold
        # return np.all(np.logical_and(v > -1,v<1),axis=1)

    def evaluate_value(self, locations, ignore_regions=False, *, block=None):
        """
        Return the value of the fault surface scalar field

        Parameters
        ----------
        locations - numpy array
            location to evaluate scalar field
        ignore_regions : bool
            do not apply the regions of the fault (for example an abutting fault)
        block : dict, optional
            fault block, maps fault names to +1 (hanging wall), -1 (footwall) or
            0 (absent); see :meth:`GeologicalModel.evaluate_feature_block_value`.
            If the block names this fault with +1 or -1, the value is put on that
            side (``side * |gx|``), so a region defined by this fault gives the
            same answer at every point.

        Returns
        -------

        """
        # v = np.zeros(locations.shape[0])
        # v[:] = np.nan
        # mask =
        # mask = np.zeros(locations.shape[0]).astype(bool)
        # mask[:] = True
        # # check regions
        # for r in self.regions:
        #     try:
        #         mask = np.logical_and(mask, r(locations))
        #     except:
        #         logger.error("nan slicing")
        # v[mask] = self.__getitem__(0).evaluate_value(locations[mask, :])
        block = check_block(block)
        v = self.__getitem__(0).evaluate_value(
            locations, ignore_regions=ignore_regions, **block_kwargs(block)
        )
        return force_side(v, block_side(block, self.name))

    def mean(self):
        return self.__getitem__(0).mean()

    def max(self):
        return self.__getitem__(0).max()

    def min(self):
        return self.__getitem__(0).min()

    def evaluate_gradient(self, locations):
        """
        Return the fault slip direction at the location

        Parameters
        ----------
        locations - numpy array Nx3


        Returns
        -------

        """
        v = np.zeros(locations.shape)
        v[:, :] = np.nan
        mask = np.zeros(locations.shape[0]).astype(bool)
        mask[:] = True
        # check regions
        for r in self.regions:
            try:
                mask = np.logical_and(mask, r(locations))
            except (ValueError, IndexError) as e:
                logger.error(f"nan slicing: {e}")
        # need to scale with fault displacement
        v[mask, :] = self.__getitem__(1).evaluate_gradient(locations[mask, :])
        v[mask, :] /= np.linalg.norm(v[mask, :], axis=1)[:, None]
        scale = self.displacementfeature.evaluate_value(locations[mask, :])
        v[mask, :] *= scale[:, None] * self.displacement
        return v

    def _shared_frame_members(self, tetra=False):
        """Get the frame members that can share one grid lookup.

        The fast path is only safe when all of these are true for the three
        members of the frame:

        - each member is a plain GeologicalFeature with a discrete interpolator
          on a StructuredGrid that has the uniform cell lookup (with ``tetra``:
          on a P1 TetMesh),
        - the grids have equal geometry and the interpolators have equal
          transforms,
        - no member has faults,
        - the regions of the members are the same objects, so one mask is
          valid for all members.

        Parameters
        ----------
        tetra : bool
            accept members on a TetMesh instead of a StructuredGrid

        Returns
        -------
        list or None
            the three members, or None if the legacy calls are needed
        """
        from loop_interpolation import DiscreteInterpolator

        from LoopStructural.common.supports import StructuredGrid, TetMesh

        from .._geological_feature import GeologicalFeature

        try:
            members = [self.__getitem__(i) for i in range(3)]
        except (IndexError, KeyError, TypeError):
            return None
        reference = None
        for member in members:
            if type(member).evaluate_value is not GeologicalFeature.evaluate_value:
                return None
            if type(member).evaluate_gradient is not GeologicalFeature.evaluate_gradient:
                return None
            if len(member.faults) > 0:
                return None
            interpolator = member.interpolator
            if not isinstance(interpolator, DiscreteInterpolator):
                return None
            # The fast path reads the node values and the support directly, so a
            # subclass with its own evaluation must use its own calls.
            for name in ("evaluate_value", "_evaluate_value_local", "_evaluate_gradient_local"):
                if getattr(type(interpolator), name) is not getattr(DiscreteInterpolator, name):
                    return None
            support = interpolator.support
            if tetra:
                if type(support) is not TetMesh:
                    return None
            elif not isinstance(support, StructuredGrid) or not support._has_uniform_lookup():
                return None
            box = interpolator.bounding_box
            description = (
                np.asarray(support.origin),
                np.asarray(support.nsteps),
                np.asarray(support.step_vector),
                None if box is None else np.asarray(box.local_origin),
                None if box is None else np.asarray(box.local_rotation),
                member.regions,
            )
            if reference is None:
                reference = description
                continue
            for index, (a, b) in enumerate(zip(reference, description)):
                if index == 5:
                    if len(a) != len(b) or any(x is not y for x, y in zip(a, b)):
                        return None
                elif a is None or b is None:
                    if a is not b:
                        return None
                elif not np.array_equal(a, b):
                    return None
        return members

    def _evaluate_frame(
        self, points, block=None, precomputed_gx=None, restored_through=(), *,
        need_gradient=False, need_values=True, need_gx=True,
    ):
        """Evaluate the three fault frame coordinates at the points.

        If the three members have equal StructuredGrid supports and no faults,
        one grid lookup gives the values of all members and the gradient of
        coordinate 1. The block and the restored faults have no effect on the
        values of a member without faults, but they go to the regions of the
        members. Other frames use the calls of the members (the legacy path).
        The lookup is not kept after this call.

        Parameters
        ----------
        points : np.ndarray
            Nx3 locations
        block : dict, optional
            checked fault block; gx is put on the side that the block gives
            for this fault, and the frame is evaluated in the block of the
            faults that displace this fault
        precomputed_gx : np.ndarray, optional
            gx already evaluated at the same points
        restored_through : sequence of FaultSegment
            faults whose restoration the points already have; the frame does
            not apply them again
        need_gradient : bool
            add the gradient of coordinate 1 to the result. This gradient is not
            normalised and it ignores the regions.
        need_values : bool
            if false, the values are not evaluated and are None
        need_gx : bool
            if false, the values of coordinate 0 are not evaluated and are None

        Returns
        -------
        tuple
            (gx, gy, gz) or (gx, gy, gz, gradient)
        """
        if precomputed_gx is not None:
            need_gx = False
        points = np.asarray(points)
        members = self._shared_frame_members() if len(points) > 0 else None
        if members is None:
            gx, gy, gz, *g = self._evaluate_frame_legacy(
                points, block, restored_through, need_gradient, need_values, need_gx
            )
            if precomputed_gx is not None:
                gx = precomputed_gx
            return (gx, gy, gz, *g)
        for member in members:
            if member.builder is not None:
                member.builder.up_to_date()
        interpolators = [member.interpolator for member in members]
        for interpolator in interpolators:
            # the same stale-frame check as GeologicalInterpolator.evaluate_value
            interpolator._check_frame()
            interpolator.update()
        support = interpolators[0].support
        local = interpolators[0]._project_points(points)
        lookup = support._lookup_points(local)
        values = [None, None, None]
        if need_values:
            mask = members[0]._calculate_mask(
                points, block=block, restored_through=restored_through
            )
            nan_rows = np.any(np.isnan(np.asarray(local)), axis=1)
            idc, inside, local_coords = lookup
            # one set of trilinear weights serves the three members
            coefs = support.trilinear(local_coords[inside, :])
            for i in range(3):
                if i == 0 and not need_gx:
                    continue
                v = support._values_from_coefficients(
                    idc, inside, coefs, np.asarray(interpolators[i].c)
                )
                # The interpolator gives NaN for points that are not finite (#413).
                v[nan_rows] = np.nan
                v[~mask] = np.nan
                values[i] = v
        if precomputed_gx is not None:
            values[0] = precomputed_gx
        if not need_gradient:
            return tuple(values)
        gradient = support._evaluate_gradient_from_lookup(lookup, interpolators[1].c)
        # The interpolator gives a NaN gradient for points that are not finite (#413).
        gradient[np.any(np.isnan(np.asarray(local)), axis=1)] = np.nan
        gradient = interpolators[1]._reproject_vectors(gradient)
        return (*values, gradient)


    def _evaluate_frame_legacy(
        self, points, block, restored_through, need_gradient, need_values, need_gx
    ):
        """Evaluate the frame with one call for each member and gradient."""
        kwargs = block_kwargs(block)
        if restored_through:
            kwargs["restored_through"] = tuple(restored_through)
        member0, member1, member2 = (self.__getitem__(i) for i in range(3))
        gx = gy = gz = g = None
        if _SHARE_CUT_FRAME_RESTORATION and self._share_restoration(
            (member0, member1, member2)
        ):
            return self._evaluate_frame_shared(
                (member0, member1, member2),
                points, block, restored_through, need_gradient, need_values, need_gx,
            )
        if need_values:
            if need_gx:
                gx = member0.evaluate_value(points, **kwargs)
            gy = member1.evaluate_value(points, **kwargs)
            gz = member2.evaluate_value(points, **kwargs)
        if need_gradient:
            g = member1.evaluate_gradient(points, ignore_regions=True, **kwargs)
        if need_gradient:
            return gx, gy, gz, g
        return gx, gy, gz

    @staticmethod
    def _share_restoration(members):
        """Tell if the three members can use one restoration of the points.

        True only if each member is a plain GeologicalFeature with faults
        enabled, and the three members have the same non-empty fault list
        (each item is the same object).
        """
        from .._geological_feature import GeologicalFeature

        for member in members:
            if type(member) is not GeologicalFeature:
                return False
            if type(member).evaluate_value is not GeologicalFeature.evaluate_value:
                return False
            if type(member).evaluate_gradient is not GeologicalFeature.evaluate_gradient:
                return False
            if not member.faults_enabled or len(member.faults) == 0:
                return False
        first = members[0].faults
        return all(
            len(m.faults) == len(first) and all(a is b for a, b in zip(m.faults, first))
            for m in members[1:]
        )

    @staticmethod
    def _evaluate_frame_shared(
        members, points, block, restored_through, need_gradient, need_values, need_gx
    ):
        """Evaluate the frame with one restoration of the points for the three members.

        The result is the same as the legacy calls. The masks use the points
        before the restoration, as GeologicalFeature.evaluate_value does.
        """
        from LoopStructural.utils._fault_block import restore_through

        m0 = members[0]
        for member in members:
            if member.builder is not None:
                member.builder.up_to_date()
        gx = gy = gz = g = None
        if need_values:
            restored = restore_through(
                points, m0.faults, block=block, restored_through=restored_through, owner=m0
            )
            out = [None, None, None]
            for i, member in enumerate(members):
                if i == 0 and not need_gx:
                    continue
                v = np.full(points.shape[0], np.nan)
                mask = member._calculate_mask(
                    points, block=block, restored_through=restored_through
                )
                v[mask] = member.interpolator.evaluate_value(restored[mask, :])
                out[i] = v
            gx, gy, gz = out
        if need_gradient:
            # The old gradient of a member with faults uses tetrahedra, so it keeps its own calls.
            kwargs = block_kwargs(block)
            if restored_through:
                kwargs["restored_through"] = tuple(restored_through)
            g = members[1].evaluate_gradient(points, ignore_regions=True, **kwargs)
            return gx, gy, gz, g
        return gx, gy, gz

    def _displacement_fraction(self, gx, gy, gz, block=None, offset=0.0):
        """The displacement at the frame coordinates, as a fraction of the displacement.

        Parameters
        ----------
        gx, gy, gz : np.ndarray
            fault frame coordinates (:meth:`_evaluate_frame`), NaN where the
            fault has no frame
        block : dict, optional
            checked fault block. If it gives a side for this fault, every
            point takes the displacement of that side: the profile itself on
            that side and its smooth continuation across the fault on the
            other side (see ``_fault_function.block_displacement``).
        offset : float
            added to gx in the profile

        Returns
        -------
        np.ndarray
            zero where a frame coordinate is NaN
        """
        side = block_side(block, self.name)
        forced = force_side(gx, side) if side in (-1, 1) else gx
        d = np.zeros(gx.shape)
        mask = np.logical_and(~np.isnan(forced), ~np.isnan(gy))
        mask = np.logical_and(mask, ~np.isnan(gz))
        d[mask] = block_displacement(
            self.faultfunction, gx[mask] + offset, forced[mask] + offset, gy[mask], gz[mask],
            side,
        )
        return d

    def evaluate_displacement(self, points, *, block=None):
        """Evaluate the displacement magnitude of the fault at the points.

        Parameters
        ----------
        points : np.ndarray
            Nx3 locations
        block : dict, optional
            fault block (see :meth:`apply_to_points`)

        Returns
        -------
        np.ndarray
            displacement magnitude, zero where the fault does not move points
        """
        block = check_block(block)
        if block_side(block, self.name) == 0:
            return np.zeros(np.shape(points)[0])
        newp = np.copy(points).astype(float)
        # evaluate fault function for all
        # points then define mask for only points affected by fault
        gx, gy, gz = self._evaluate_frame(newp, block)
        d = self._displacement_fraction(gx, gy, gz, block, offset=self.fault_offset)
        return d * self.displacement

    @public_api(tier="provisional")
    def evaluate_frame_value(self, points, coordinate: int = 0, *, block=None) -> np.ndarray:
        """Evaluate one coordinate of the fault frame, without the fault regions.

        Coordinate 0 (gx) is zero on the fault surface and positive in the
        hanging wall, so ``gx / |grad gx|`` is a signed distance to the fault
        near the fault. Coordinate 1 (gy) follows the slip direction and
        coordinate 2 (gz) the fault extent. The regions of the fault (for
        example the side of an abutting fault where the fault exists) are not
        applied: the fault surface is extended over the whole support.

        Parameters
        ----------
        points : np.ndarray
            Nx3 locations, world coordinates
        coordinate : int
            0, 1 or 2
        block : dict, optional
            fault block of the younger faults that displace this fault (see
            :meth:`GeologicalModel.evaluate_feature_block_value`). The frame
            is then the smooth frame of that block, with no jump across the
            younger faults. A side given for this fault itself has no effect.

        Returns
        -------
        np.ndarray
            N values, NaN where the frame has no support
        """
        block = check_block(block)
        points = np.asarray(points, dtype=float)
        return self.__getitem__(coordinate).evaluate_value(
            points, ignore_regions=True, **block_kwargs(block)
        )

    @public_api(tier="provisional")
    def evaluate_frame_gradient(self, points, coordinate: int = 0, *, block=None) -> np.ndarray:
        """Evaluate the gradient of one coordinate of the fault frame.

        See :meth:`evaluate_frame_value` for the parameters.

        Returns
        -------
        np.ndarray
            Nx3 gradients, NaN where the frame has no support
        """
        block = check_block(block)
        points = np.asarray(points, dtype=float)
        return self.__getitem__(coordinate).evaluate_gradient(
            points, ignore_regions=True, **block_kwargs(block)
        )

    def _tip_ends(self) -> dict:
        """Find the ends of gy and gz where the displacement profile is zero.

        Returns
        -------
        dict of int to list of int
            For coordinate 1 and 2, the ends (+1 and/or -1) where the profile
            is zero at |g| >= 1. An empty list means no tip on that coordinate.
        """
        if isinstance(self.faultfunction, FaultDisplacement):
            return {c: list(e) for c, e in self.faultfunction.tip_ends.items()}
        # A plain function of (gx, gy, gz): its tip is not known.
        return {1: [], 2: []}

    def _evaluate_tip(self, points, block, gradient: bool):
        """Evaluate the tip function and, if asked, its gradient."""
        points = np.asarray(points, dtype=float)
        value = np.full(points.shape[0], np.inf)
        grad = np.zeros(points.shape)
        for coordinate, ends in self._tip_ends().items():
            if not ends:
                continue
            g = self.evaluate_frame_value(points, coordinate, block=block)
            if len(ends) == 2:
                part, sign = 1.0 - np.abs(g), -np.sign(g)
            else:
                part, sign = 1.0 - ends[0] * g, -ends[0] * np.ones_like(g)
            if gradient:
                dg = self.evaluate_frame_gradient(points, coordinate, block=block)
                lower = (part < value) | np.isnan(part)
                grad[lower] = sign[lower, None] * dg[lower]
            value = np.where(np.isnan(part) | (part < value), part, value)
        return value, grad

    @public_api(tier="provisional")
    def evaluate_tip_value(self, points, *, block=None) -> np.ndarray:
        """Evaluate the tip function of a finite fault.

        The function is ``min(1 - |gy|, 1 - |gz|)`` over the frame coordinates
        whose displacement profile goes to zero at ``|g| = 1`` (``1 - g`` or
        ``1 + g`` if the profile is zero at one end only). It is positive where
        the fault displaces points, zero on the tip line and negative beyond.
        Beyond the tip the displacement is exactly zero, so the fields of the
        two fault blocks are equal there.

        Parameters
        ----------
        points : np.ndarray
            Nx3 locations, world coordinates
        block : dict, optional
            fault block of the faults that displace this fault (see
            :meth:`evaluate_frame_value`)

        Returns
        -------
        np.ndarray
            N values; ``inf`` everywhere if the fault has no tip (its profile
            is not zero at ``|g| = 1``, or the fault function is not a
            :class:`FaultDisplacement`); NaN where the frame has no support
        """
        return self._evaluate_tip(points, check_block(block), gradient=False)[0]

    @public_api(tier="provisional")
    def evaluate_tip_gradient(self, points, *, block=None) -> np.ndarray:
        """Evaluate the gradient of :meth:`evaluate_tip_value`.

        Returns
        -------
        np.ndarray
            Nx3 gradients of the frame coordinate that gives the minimum;
            zero if the fault has no tip
        """
        return self._evaluate_tip(points, check_block(block), gradient=True)[1]

    def apply_to_points(
        self, points, reverse=False, precomputed_gx=None, *, block=None, restored_through=()
    ):
        """
        Unfault the array of points

        Parameters
        ----------
        points - numpy array Nx3
        precomputed_gx - optional pre-evaluated gx values (same points, avoids duplicate evaluation)
        block : dict, optional
            fault block: maps fault names to +1 (hanging wall), -1 (footwall)
            or 0 (absent). If it names this fault, every point is restored as
            if it were on that side (0: the points are not moved). A point on
            the other side takes the smooth continuation of the displacement
            profile of that side across the fault, so the restored field is
            C2 across the fault surface (see
            ``_fault_function.block_displacement``). The block
            is also used to evaluate the frame of this fault, so a fault that
            younger faults displace is evaluated in the block of those faults.
            The call changes no state.
        restored_through : sequence of FaultSegment, optional
            faults whose restoration the points already have. The frame of
            this fault was built in the space restored by the younger faults
            that displace it, so it is evaluated at the points as they are,
            without applying those faults a second time.

        Returns
        -------

        """
        logger.info(f'Applying fault {self.name} to points {points.shape}')
        block = check_block(block)
        if block_side(block, self.name) == 0:
            return np.copy(points).astype(float)
        kwargs = block_kwargs(block)
        if restored_through:
            kwargs["restored_through"] = tuple(restored_through)
        steps = self.steps
        newp = np.copy(points).astype(float)
        # evaluate fault function for all points
        # then define mask for only points affected by fault
        # gx may be supplied by caller to avoid re-evaluation (precomputed from region check)
        gx, gy, gz = self._evaluate_frame(
            newp, block, precomputed_gx=precomputed_gx, restored_through=restored_through
        )
        d = self._displacement_fraction(gx, gy, gz, block)
        mask = np.abs(d) > 0.0

        d *= self.displacement
        if reverse:
            d *= -1.0
        members = self._shared_frame_members() if np.any(mask) else None
        if members is not None:
            newp[mask] = self._integrate_cells(
                newp[mask], members[1].interpolator, block, restored_through, -1.0 if reverse else 1.0
            )
            return newp
        members = self._shared_frame_members(tetra=True) if np.any(mask) else None
        if members is not None:
            newp[mask] = self._integrate_tets(
                newp[mask], members, block, restored_through, -1.0 if reverse else 1.0
            )
            return newp
        # shortcut: a frame cut by younger faults (no single grid) keeps the fixed-step
        # Euler integration, which jumps at cell faces; upgrade when the native kernel lands.
        for _i in range(steps):
            if _i == 0:
                # Reuse gx/gy/gz from the initial full-array evaluation above — newp[mask] hasn't
                # moved yet on the first iteration, so values are identical.
                gx_m = gx[mask]
                gy_m = gy[mask]
                gz_m = gz[mask]
                g = self._evaluate_frame(
                    newp[mask, :], block, restored_through=restored_through,
                    need_gradient=True, need_values=False,
                )[3]
            else:
                gx_m, gy_m, gz_m, g = self._evaluate_frame(
                    newp[mask, :], block, restored_through=restored_through, need_gradient=True
                )
            # A frame cut by younger faults has no single gradient on a cutting fault, so the
            # gradient is NaN there (#421). A step only needs a direction: use the gradient
            # of the frame without the cutting faults at that point. A frame without cutting
            # faults keeps a NaN gradient, so its points stay NaN (spec 005).
            missing = np.isnan(g).any(axis=1) & ~np.isnan(newp[mask, :]).any(axis=1)
            if np.any(missing) and getattr(self.__getitem__(1), "faults", None):
                g[missing] = self.__getitem__(1).interpolator.evaluate_gradient(
                    newp[mask, :][missing]
                )
            gx, gy, gz = gx_m, gy_m, gz_m  # alias for block below
            # # get the fault frame val/grad for the points
            # determine displacement magnitude, for constant displacement
            # hanging wall should be > 0
            mask2 = np.logical_and(~np.isnan(gx), ~np.isnan(gy))
            mask2 = np.logical_and(mask2, ~np.isnan(gz))
            d = self._displacement_fraction(gx, gy, gz, block)
            d *= self.displacement
            if reverse:
                # forward (geological) movement: the opposite of the restoration
                d *= -1.0
            # normalise when length is >0
            g_mag = np.zeros(g.shape[0])
            g_mag[mask2] = np.linalg.norm(g[mask2], axis=1)
            # g_mag = np.linalg.norm(g[mask2], axis=1)
            g[g_mag > 0.0] /= g_mag[g_mag > 0, None]
            # multiply displacement vector by the displacement magnitude for
            # step

            g *= (1.0 / steps) * d[:, None]
            # newp[mask, :].copy()
            # apply displacement
            newp[mask, :] += g

        return newp

    def _integrate_cells(self, points, interpolator, block, restored_through, sign, max_steps=1000):
        """Move points along the slip direction, one step per grid cell.

        The slip direction is the gradient of frame coordinate 1. On the grid
        of the frame this gradient is a different polynomial in each cell, so
        it jumps at the cell faces. A step of fixed length that crosses a face
        uses the direction of one cell for the whole step, and two near points
        that cross the face in different steps go to different places: the
        restored field jumps. Here each step ends at the next face of the cell
        (the method of Pollock 1988 for groundwater path lines), so a step uses
        the polynomial of one cell only and the result is continuous. Each step
        is a 2nd-order (Heun) step: its second stage uses the polynomial of the
        same cell, extended past the face if necessary.

        Parameters
        ----------
        points : np.ndarray
            Nx3 points with a displacement that is not zero
        interpolator : DiscreteInterpolator
            the interpolator of frame coordinate 1, on a StructuredGrid
        block, restored_through
            as for :meth:`apply_to_points`
        sign : float
            1 to restore, -1 for the forward movement
        max_steps : int
            guard against a point that cannot leave a face; the time that is
            left is then used in one step

        Returns
        -------
        np.ndarray
            the moved points
        """
        support = interpolator.support
        c = np.asarray(interpolator.c)
        h = np.asarray(support.step_vector, dtype=float)
        lo = np.asarray(support.origin, dtype=float)
        ncell = np.asarray(support.nsteps) - 1
        hi = lo + h * ncell
        nx, ny = int(support.nsteps[0]), int(support.nsteps[1])
        offsets = np.array([0, 1, nx, nx + 1, nx * ny, nx * ny + 1, nx * ny + nx, nx * ny + nx + 1])

        def displacement(p):
            gx, gy, gz = self._evaluate_frame(p, block, restored_through=restored_through)
            return self._displacement_fraction(gx, gy, gz, block) * self.displacement * sign

        def cell_gradient(cell, local):
            # the trilinear polynomial of the cell, not clipped to the cell
            corners = (cell[:, 0] + nx * cell[:, 1] + nx * ny * cell[:, 2])[:, None] + offsets
            lookup = (corners, np.ones(len(cell), bool), (local - lo - h * cell) / h)
            return support._evaluate_gradient_from_lookup(lookup, c)

        p = np.array(points, dtype=float)
        t = np.where(np.isnan(p).any(axis=1), 0.0, 1.0)  # fraction of the slip still to do
        previous = np.zeros_like(p)  # direction of the last step, in the grid frame
        for iteration in range(max_steps + 1):
            active = np.nonzero(t > 1e-12)[0]
            if len(active) == 0:
                break
            d = displacement(p[active])
            local = np.asarray(interpolator._project_points(p[active]))
            inside = np.all((local >= lo) & (local <= hi), axis=1)
            # a point without displacement or outside the frame stops, as in the Euler steps
            moving = (d != 0) & inside
            t[active[~moving]] = 0.0
            active, d, local = active[moving], d[moving], local[moving]
            # a point on a face takes the cell ahead of it in the direction of motion
            q = (local - lo) / h + 1e-6 * previous[active]
            cell = np.clip(np.floor(q).astype(np.int64), 0, ncell - 1)
            g = cell_gradient(cell, local)
            norm = np.linalg.norm(g, axis=1)
            t[active[norm == 0]] = 0.0
            keep = norm > 0
            active, d, local, cell, g, norm = (
                x[keep] for x in (active, d, local, cell, g, norm)
            )
            u = g / norm[:, None]
            motion = u * np.sign(d)[:, None]
            with np.errstate(divide="ignore", invalid="ignore"):
                s = (lo + h * (cell + (motion > 0)) - local) / motion
            s[~np.isfinite(s) | (s < 0)] = np.inf
            dt = np.minimum(t[active], s.min(axis=1) / np.abs(d))
            # a point on a face whose new cell points back across it (the faces of a
            # sliding path) crosses with a short step instead of a step of zero
            short = 0.5 * h.min() / np.abs(d)
            dt = np.where(dt > 0, dt, np.minimum(t[active], short))
            if iteration == max_steps:
                dt = t[active]
            k1 = u * d[:, None]
            trial = local + k1 * dt[:, None]
            d1 = displacement(np.asarray(interpolator._reproject_points(trial)))
            # The step leaves the mask or the frame, where the slip stops. A Heun step
            # would stop up to half a cell away. Where the profile tapers to 0 the path
            # slows and does not reach it: keep the Heun step. Find where on the first
            # stage by bisection, and tell a jump from a taper by D next to it.
            ends = np.nonzero((d1 == 0) | np.isnan(d1))[0]
            if len(ends):
                a, b, da = np.zeros(len(ends)), dt[ends], d[ends]
                start, k = local[ends], k1[ends]
                for _ in range(BOUNDARY_BISECTIONS):
                    m = 0.5 * (a + b)
                    dm = displacement(np.asarray(interpolator._reproject_points(start + k * m[:, None])))
                    out = (dm == 0) | np.isnan(dm)
                    a, b, da = np.where(out, a, m), np.where(out, m, b), np.where(out, da, dm)
                jump = np.abs(da) > BOUNDARY_TAPER * np.abs(d[ends])
                stop = np.zeros(len(active), bool)
                stop[ends[jump]] = True
                p[active[stop]] = np.asarray(
                    interpolator._reproject_points(start[jump] + k[jump] * b[jump, None])
                )
                t[active[stop]] = 0.0
                keep = ~stop
                active, d, local, cell, u, motion, dt, k1, trial, d1 = (
                    x[keep] for x in (active, d, local, cell, u, motion, dt, k1, trial, d1)
                )
            g1 = cell_gradient(cell, trial)
            norm1 = np.linalg.norm(g1, axis=1)
            u1 = np.where(norm1[:, None] > 0, g1 / np.where(norm1 > 0, norm1, 1.0)[:, None], u)
            step = 0.5 * dt[:, None] * (k1 + u1 * d1[:, None])
            p[active] = np.asarray(interpolator._reproject_points(local + step))
            t[active] -= dt
            length = np.linalg.norm(step, axis=1)
            previous[active] = np.where(
                length[:, None] > 0, step / np.where(length > 0, length, 1.0)[:, None], motion
            )
        return p

    def _integrate_tets(self, points, members, block, restored_through, sign, max_steps=1000):
        """Move points along the slip direction, one step per tetrahedron.

        As :meth:`_integrate_cells`, on a P1 TetMesh. The gradient of frame
        coordinate 1 is constant in each tetrahedron and jumps at each face. Where
        the gradients of two tetrahedra point at each other, a path has no way
        forward and near points go to different places. So the slip direction is
        the gradient averaged at the nodes (weighted by volume) and interpolated
        in each tetrahedron: it is continuous. It is one linear polynomial in each
        tetrahedron, so each step ends at the next face of its tetrahedron.

        Parameters
        ----------
        points : np.ndarray
            Nx3 points with a displacement that is not zero
        members : list
            the three frame members, from ``_shared_frame_members(tetra=True)``
        block, restored_through
            as for :meth:`apply_to_points`
        sign : float
            1 to restore, -1 for the forward movement
        max_steps : int
            guard against a point that cannot leave a face; the time that is
            left is then used in one step

        Returns
        -------
        np.ndarray
            the moved points
        """
        interpolator = members[1].interpolator
        support = interpolator.support
        values = [np.asarray(m.interpolator.c) for m in members]
        c = values[1]
        h = np.asarray(support.step_vector, dtype=float)
        elements = np.asarray(support.elements)
        # bary_gradients[:, :, k] is the gradient of barycentric coordinate k
        corners = np.asarray(support.nodes)[elements]
        edges = corners[:, 1:] - corners[:, :1]
        volume = np.abs(np.linalg.det(edges))
        inverse = np.linalg.inv(edges)
        bary_gradients = np.concatenate([-inverse.sum(axis=2, keepdims=True), inverse], axis=2)
        weighted = np.einsum("ijk,ik->ij", bary_gradients, c[elements]) * volume[:, None]
        count = len(support.nodes)
        node_gradients = np.column_stack(
            [np.bincount(elements.ravel(), np.repeat(w, 4), count) for w in weighted.T]
        )
        node_gradients /= np.bincount(elements.ravel(), np.repeat(volume, 4), count)[:, None]

        def direction(tetra, bary):
            # the unit slip direction, and the zero vector where there is none
            g = np.einsum("ik,ikj->ij", bary, node_gradients[elements[tetra]])
            norm = np.linalg.norm(g, axis=1)[:, None]
            return np.divide(g, norm, out=np.zeros_like(g), where=norm > 0)

        def displacement(p):
            # As _evaluate_frame for members without faults, with one element search
            # for the three members (they share the mesh, the transform and the regions).
            bary, tetra, inside = support.evaluate_shape(interpolator._project_points(p))
            inside &= members[0]._calculate_mask(p, block=block, restored_through=restored_through)
            nodes = support.elements[tetra[inside]]
            g = np.full((3, len(p)), np.nan)
            for i in range(3):
                g[i, inside] = np.sum(bary[inside] * values[i][nodes], axis=1)
            return self._displacement_fraction(*g, block) * self.displacement * sign

        p = np.array(points, dtype=float)
        t = np.where(np.isnan(p).any(axis=1), 0.0, 1.0)  # fraction of the slip still to do
        for iteration in range(max_steps + 1):
            active = np.nonzero(t > 1e-12)[0]
            if len(active) == 0:
                break
            d = displacement(p[active])
            local = np.asarray(interpolator._project_points(p[active]))
            bary, tetra, inside = support.evaluate_shape(local)
            # a point without displacement or outside the frame stops, as in the Euler steps
            moving = (d != 0) & ~np.isnan(d) & inside
            t[active[~moving]] = 0.0
            active, d, local, bary, tetra = (x[moving] for x in (active, d, local, bary, tetra))
            u = direction(tetra, bary)
            keep = np.any(u != 0, axis=1)
            t[active[~keep]] = 0.0
            active, d, local, tetra, u = (x[keep] for x in (active, d, local, tetra, u))
            motion = u * np.sign(d)[:, None]
            # a point on a face takes the element ahead of it in the direction of motion;
            # a probe past the border of the mesh uses the element of the point itself
            _, ahead, inside = support.evaluate_shape(local + 1e-6 * h * motion)
            tetra = np.where(inside, ahead, tetra)
            # barycentric coordinates of the point in the element, and their rates along the ray
            bg = bary_gradients[tetra]
            bary = np.einsum("ijk,ij->ik", bg, local - corners[tetra, 0])
            bary[:, 0] += 1.0
            rate = np.einsum("ijk,ij->ik", bg, motion)
            with np.errstate(divide="ignore", invalid="ignore"):
                s = np.where(rate < 0, -bary / rate, np.inf)
            s[~np.isfinite(s) | (s < 0)] = np.inf
            dt = np.minimum(t[active], s.min(axis=1) / np.abs(d))
            # a point on an edge or a face that the path grazes: a short step instead
            # of a step of zero
            short = 0.5 * h.min() / np.abs(d)
            dt = np.where(dt > 0, dt, np.minimum(t[active], short))
            if iteration == max_steps:
                dt = t[active]
            k1 = u * d[:, None]
            trial = local + k1 * dt[:, None]
            d1 = displacement(np.asarray(interpolator._reproject_points(trial)))
            # As _integrate_cells: a step that leaves the mask or the frame stops on the
            # boundary (bisection of the first stage); a profile that tapers keeps the step.
            ends = np.nonzero((d1 == 0) | np.isnan(d1))[0]
            if len(ends):
                a, b, da = np.zeros(len(ends)), dt[ends], d[ends]
                start, k = local[ends], k1[ends]
                for _ in range(BOUNDARY_BISECTIONS):
                    m = 0.5 * (a + b)
                    dm = displacement(np.asarray(interpolator._reproject_points(start + k * m[:, None])))
                    out = (dm == 0) | np.isnan(dm)
                    a, b, da = np.where(out, a, m), np.where(out, m, b), np.where(out, da, dm)
                jump = np.abs(da) > BOUNDARY_TAPER * np.abs(d[ends])
                stop = np.zeros(len(active), bool)
                stop[ends[jump]] = True
                p[active[stop]] = np.asarray(
                    interpolator._reproject_points(start[jump] + k[jump] * b[jump, None])
                )
                t[active[stop]] = 0.0
                keep = ~stop
                active, d, local, tetra, bary, rate, dt, k1, d1 = (
                    x[keep] for x in (active, d, local, tetra, bary, rate, dt, k1, d1)
                )
            # the second stage uses the polynomial of the same element
            u1 = direction(tetra, bary + rate * (np.abs(d) * dt)[:, None])
            step = 0.5 * dt[:, None] * (k1 + u1 * d1[:, None])
            p[active] = np.asarray(interpolator._reproject_points(local + step))
            t[active] -= dt
        return p

    def apply_to_vectors(
        self, vector: np.ndarray, scale_parameter: float = 1.0, *, restored_through=()
    ) -> np.ndarray:
        """Rotates the vector through the fault displacement field

        Parameters
        ----------
        vector : np.ndarray
            Nx6 array of vectors x,y,z,vx,vy,vz
        """

        # define a regular tetrahedron as a mask to apply to every vector observation.
        # the regular tetrahedron is located at the location of the vector datapoint
        # and the corner values of the tetrahedron are defined by setting the barycenter
        # of the tetrahedron as 0 and then using the vector to calculate the values of the
        # corner assuming the tetra is a P1 tetra with a linear gradient.
        # a scaling parameter is used to determine the size of the tetrahedron
        # the nodes of the tetrahedron are then restored by the fault and then gradient is
        # recalculated using the updated node positions but the original corner values

        tetrahedron = regular_tetraherdron_for_points(vector[:, :3], scale_parameter)
        corners = np.einsum('ikj,ij->ik', tetrahedron - vector[:, None, :3], vector[:, 3:])

        kwargs = {"restored_through": tuple(restored_through)} if restored_through else {}
        tetrahedron = self.apply_to_points(tetrahedron.reshape(-1, 3), **kwargs).reshape(-1, 4, 3)
        v = gradient_from_tetrahedron(tetrahedron, corners)

        return v

    def add_abutting_fault(self, abutting_fault_feature, positive=None):

        # check whether the fault is on the hanging wall or footwall of abutting fault
        abutting_region = None
        if positive is None:
            pts = (
                self.__getitem__(0).builder.data[["X", "Y", "Z"]].to_numpy()
            )  # get_value_constraints()
            abut_value = np.nanmedian(abutting_fault_feature.evaluate_value(pts))
            positive = abut_value > 0
        # we want to crop the fault by the abutting
        # fault so create a positive/neg region and
        # include the fault centre and normal vector to help
        # outside of the fault interpolation support
        if positive:
            abutting_region = PositiveRegion(
                abutting_fault_feature,
                vector=abutting_fault_feature.fault_normal_vector,
                point=abutting_fault_feature.fault_centre,
            )
        if not positive:
            abutting_region = NegativeRegion(
                abutting_fault_feature,
                vector=abutting_fault_feature.fault_normal_vector,
                point=abutting_fault_feature.fault_centre,
            )
        self.abut[abutting_fault_feature.name] = abutting_region
        self.__getitem__(0).add_region(abutting_region)
        return abutting_region
    def save(self, filename, scalar_field=True, slip_vector=True, surface=True):
        """
        Save the fault to a file

        Parameters
        ----------
        filename - str
            filename to save to

        Returns
        -------

        """
        filename = str(filename)
        ext = filename.split(".")[-1]
        info = ''
        if scalar_field:
            if ext == '.geoh5':
                info = ''
            else:
                info = '_scalar_field'
            a = self.features[0].scalar_field()
            a.merge(self.features[1].scalar_field())
            a.merge(self.features[2].scalar_field())
            a.merge(self.displacementfeature.scalar_field())
            a.save(f'{filename}{info}.{ext}')
        if slip_vector:
            if ext == '.geoh5':
                info = ''
            else:
                info = '_slip_vector'
            self.vector_field().save(f'{filename}{info}.{ext}')
        if surface:
            if ext == '.geoh5':
                info = ''
            else:
                info = '_surface'
            self.surfaces([0])[0].save(f'{filename}{info}.{ext}')
