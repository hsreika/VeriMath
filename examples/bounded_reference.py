"""Grade a numeric answer when the true reference is known only within rational bounds."""

from fractions import Fraction

from verimath import Verifier


class BoundedReference:
    """Prepare certified lower and upper bounds in the same units as the answer."""

    def __init__(self, lower: Fraction, upper: Fraction, *, abs_tol: str, completion: bool = False):
        verifier = Verifier(abs_tol=abs_tol, completion=completion)
        if lower > upper:
            raise ValueError("lower bound exceeds upper bound")
        if upper - lower > 2 * Fraction(abs_tol):
            raise ValueError("refine the bounds to at most twice the absolute tolerance")
        self.lower = verifier.prepare(str(lower))
        self.upper = verifier.prepare(str(upper))

    def grade(self, answer: str) -> bool | None:
        """Return an agreed grade, or None when the evidence leaves it undecided."""
        first = self.lower.verify(answer).equivalent
        if first is None:
            return None
        second = self.upper.verify(answer).equivalent
        # The two tolerance bands overlap. Their intersection guarantees credit,
        # and a candidate outside their union is too far from every possible key.
        return first if first == second else None


if __name__ == "__main__":
    # Cubing these rationals certifies the enclosure before any answers are graded.
    lo, hi = Fraction("3.10723"), Fraction("3.10724")
    assert lo**3 < 30 < hi**3
    key = BoundedReference(lo, hi, abs_tol="0.001")
    for submission in ("3.108", "3.101", "3.108235"):
        print(submission, key.grade(submission))
