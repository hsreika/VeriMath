"""Command-line entry point for the installed Python package."""
import sys

from ._native import _run_cli


def main() -> int:
    try:
        return _run_cli(sys.argv[1:])
    except UnicodeEncodeError:
        print("VeriMath arguments must be valid Unicode.", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
