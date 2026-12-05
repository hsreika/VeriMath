"""Shared measurements and local destinations for repeatable benchmark runs."""
from pathlib import Path
from tempfile import mkdtemp

OUTPUT = Path(__file__).resolve().parents[1] / ".tools" / "benchmarks"


def new_run(suite):
    OUTPUT.mkdir(parents=True, exist_ok=True)
    return Path(mkdtemp(prefix=f"{suite}-", dir=OUTPUT))


def nearest_rank(ordered, percent):
    """Nearest rank for an already sorted, nonempty sequence and an integer percentile."""
    if not ordered or not 1 <= percent <= 100:
        raise ValueError("a percentile needs observations and a rank from 1 to 100")
    return ordered[(len(ordered) * percent - 1) // 100]
