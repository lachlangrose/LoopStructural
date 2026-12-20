# Verification: spec 031 python recipe builder

This file is written in ASD-STE100 Simplified Technical English.

## Pull request body

Golden-reference-reason: new analytic case an_onlap_unconformity for the spec 031 onlap scenario (onlap on the older group)

## T013 golden reference

Write command (from the repository root):

`.venv/bin/python -m tests.model_golden.regenerate --write --case an_onlap_unconformity --reason "new analytic case an_onlap_unconformity for the spec 031 onlap scenario"`

Check-mode result: `.venv/bin/python -m tests.model_golden.regenerate --case an_onlap_unconformity` prints "1 cases valid" and exits with code 0.

Files written in `tests/model_golden/cases/an_onlap_unconformity/`:

- `recipe.yaml`
- `data.csv`
- `reference.json`
- `reference.npz`

The command did not write `surfaces.npz`. No other case changed.

Run time of the write command: about 6 seconds.
