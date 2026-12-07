# loop-common-core

The common Rust crate of LoopStructural: shared mesh, grid, transform and support types.
It has no host dependency, so it builds for WebAssembly.

## Tetrahedral mesh

Three ways to make a mesh:

- `TetraSupport::new`: from node and element arrays, with `Order::P1` or `Order::P2`.
- `read_tetgen` or `read_tetgen_paths`: from TetGen `.node`, `.ele` and `.neigh` files.
  TetGen is not a dependency. The reader is plain Rust. kiridashi is not used.
- `TetraSupport::from_grid`: from a structured grid. Each cell is split into tetrahedra.

Lookup uses an oriented box and a table of cells. On a shared face, edge or node,
the element with the lowest index wins.

`locate_batch` takes world coordinates: `3n` values for `n` points. It runs in
parallel when the feature `parallel` is on.

Shape functions: `shape` and `shape_gradients`. The P2 node order is the 4 corners,
then the edge nodes for the corner pairs (2,3), (0,3), (0,1), (1,2), (1,3), (0,2).

`quality()` returns a `QualityReport`. It holds the dihedral angle and radius ratio
of each element, and the minimum and mean of each.
