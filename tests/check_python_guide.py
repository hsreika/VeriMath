"""Run each Python console example from the guide in a fresh namespace."""
import argparse
import doctest
from importlib.metadata import version
from pathlib import Path
import re


GUIDE = Path(__file__).resolve().parents[1] / "docs" / "python.md"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--public", action="store_true", help="exercise the public-wheel sections")
    args = parser.parse_args()
    text = GUIDE.read_text(encoding="utf-8")
    installed = version("verimath")
    release = tuple(map(int, re.match(r"(\d+)\.(\d+)\.(\d+)", installed).groups()))
    # Version notes apply to just the following example, including when a guide is reordered.
    examples = r"(?:^Requires VeriMath (\d+\.\d+\.\d+) or later\.\n\n)?^~~~pycon\n(.*?)^~~~$"

    blocks = 0
    runner = doctest.DocTestRunner()
    for match in re.finditer(examples, text, re.MULTILINE | re.DOTALL):
        minimum, example = match.groups()
        if args.public and minimum and release < tuple(map(int, minimum.split("."))):
            continue
        start = text.count("\n", 0, match.start(2))
        test = doctest.DocTestParser().get_doctest(
            example, {}, f"{GUIDE.name}:{start + 1}", str(GUIDE), start)
        if not test.examples:
            raise ValueError(f"Empty console example at {GUIDE.name}:{start + 1}")
        runner.run(test)
        blocks += 1
    if not blocks:
        raise ValueError(f"No Python console examples found in {GUIDE}")
    failed, attempted = runner.summarize()
    print(f"VeriMath {installed}: {blocks} independent examples, "
          f"{attempted} prompts, {failed} failures")
    return int(bool(failed))


if __name__ == "__main__":
    raise SystemExit(main())
