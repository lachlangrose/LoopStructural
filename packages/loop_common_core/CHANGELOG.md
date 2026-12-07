# Changelog

## Unreleased

### Features

* **loop-interpolation-core:** add `SparseProblem`, a weighted least-squares problem with free sparse rows. It uses a Jacobi preconditioned CG solver and a ridge term. `loop-model-core` uses it for the native build of folds and meshes (spec 011).

## 0.1.0 (2026-10-28)


### Features

* **loop-interpolation-core:** add a low-memory native solver for Python and the browser ([#354](https://github.com/Loop3D/LoopStructural/issues/354)) ([e5c7539](https://github.com/Loop3D/LoopStructural/commit/e5c7539c63c64d4cdc18e6b9eb76d44386ad4e92))
