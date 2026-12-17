"""Run experiments by name, or ``all``. See :mod:`.experiments`."""

import argparse
import logging
import time

from . import experiments_faults, experiments_frames  # noqa: F401  (they register experiments)
from .experiments import REGISTRY


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("names", nargs="+", choices=["all", *REGISTRY])
    args = parser.parse_args()
    logging.disable(logging.CRITICAL)
    for name in list(REGISTRY) if "all" in args.names else args.names:
        started = time.perf_counter()
        print(f"== {name}", flush=True)
        REGISTRY[name]()
        print(f"== {name}: {time.perf_counter() - started:.0f} s", flush=True)


if __name__ == "__main__":
    main()
