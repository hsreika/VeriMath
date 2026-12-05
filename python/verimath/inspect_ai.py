"""Grade stored model completions in Inspect AI evaluations."""
from typing import Literal, TypedDict, Unpack

from anyio.to_thread import run_sync
from inspect_ai.scorer import CORRECT, INCORRECT, Score, Scorer, Target, accuracy, scorer
from inspect_ai.solver import TaskState

from . import Verifier
from ._references import OPERATIONAL, grade_references


class _VerifierLimits(TypedDict, total=False):
    input_bytes: int
    depth: int
    tokens: int
    bits: int
    degree: int
    work: int
    timeout_ms: int


@scorer(metrics=[accuracy()])
def math_answer(*, variable: str | None = None, choices: str | None = None, assignments: str | None = None, variables: str | None = None,
                answer_type: Literal["auto", "complex", "count", "interval", "linear_factorization", "matrix", "mixed_number", "periodic", "ratio", "rational_function", "tuple", "tuple_set", "set"] | None = None,
                unit: str | None = None, require_unit: bool = False, abs_tol: str | None = None,
                extraction: Literal["strict", "completion", "final_line", "gsm8k"] = "completion",
                **limits: Unpack[_VerifierLimits]) -> Scorer:
    """Compare the final completion with one or more acceptable mathematical answers.

    Accuracy includes only decided comparisons. Candidate parsing or support gaps
    leave a sample unscored. Invalid references and verification limits raise errors.
    """
    verifier = Verifier(variable=variable, choices=choices, assignments=assignments, variables=variables, answer_type=answer_type, unit=unit,
                        require_unit=require_unit, abs_tol=abs_tol, extraction=extraction, **limits)

    def grade(actual: str, target: Target) -> Score:
        index, result = grade_references(verifier, target, actual)
        if result.side == "expected":
            raise ValueError(f"reference {index}: {result.status}: {result.message}")
        if result.status in OPERATIONAL:
            raise RuntimeError(f"reference {index}, {result.side}: {result.status}: {result.message}")
        metadata = {"reference_index": index, "status": result.status, "side": result.side,
                    "offset": result.offset, "witness": result.witness}
        if result.equivalent is None:
            return Score.unscored(reason=result.status, explanation=result.message, metadata=metadata)
        return Score(value=CORRECT if result.equivalent else INCORRECT,
                     explanation=result.message, metadata=metadata)

    async def score(state: TaskState, target: Target) -> Score:
        return await run_sync(grade, state.output.completion, target)

    return score
