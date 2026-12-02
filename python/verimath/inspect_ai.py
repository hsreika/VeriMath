"""Grade stored model completions in Inspect AI evaluations."""
from typing import Literal, TypedDict, Unpack

from anyio.to_thread import run_sync
from inspect_ai.scorer import CORRECT, INCORRECT, Score, Scorer, Target, accuracy, scorer
from inspect_ai.solver import TaskState

from . import Result, VerificationError, Verifier


class _VerifierLimits(TypedDict, total=False):
    input_bytes: int
    depth: int
    tokens: int
    bits: int
    degree: int
    work: int
    timeout_ms: int


@scorer(metrics=[accuracy()])
def math_answer(*, variable: str | None = None, choices: str | None = None,
                answer_type: Literal["auto", "interval", "mixed_number", "ratio", "tuple", "set"] | None = None,
                unit: str | None = None, require_unit: bool = False, abs_tol: str | None = None,
                extraction: Literal["strict", "completion", "final_line", "gsm8k"] = "completion",
                **limits: Unpack[_VerifierLimits]) -> Scorer:
    """Compare the final completion with one or more acceptable mathematical answers.

    Accuracy includes only decided comparisons. Candidate parsing or support gaps
    leave a sample unscored. Invalid references and verification limits raise errors.
    """
    verifier = Verifier(variable=variable, choices=choices, answer_type=answer_type, unit=unit,
                        require_unit=require_unit, abs_tol=abs_tol, extraction=extraction, **limits)

    def grade(actual: str, target: Target) -> Score:
        if not target:
            raise ValueError("VeriMath requires at least one reference answer")
        # Validate every alternative, including those following a matching key.
        references = []
        for index, expected in enumerate(target, 1):
            try:
                references.append(verifier.prepare(expected))
            except VerificationError as exc:
                raise ValueError(f"reference {index}: {exc.result.status}: {exc.result.message}") from exc

        selected: tuple[int, Result] | None = None
        for index, reference in enumerate(references, 1):
            result = reference.verify(actual)
            if result.status in {"resource_limit_exceeded", "timeout", "cancelled", "internal_execution_failure"}:
                raise RuntimeError(f"reference {index}, {result.side}: {result.status}: {result.message}")
            if result.equivalent is True:
                selected = (index, result)
                break
            if selected is None or (selected[1].equivalent is False and result.equivalent is None):
                selected = (index, result)

        assert selected is not None
        index, result = selected
        metadata = {"reference_index": index, "status": result.status, "side": result.side,
                    "offset": result.offset, "witness": result.witness}
        if result.equivalent is None:
            return Score.unscored(reason=result.status, explanation=result.message, metadata=metadata)
        return Score(value=CORRECT if result.equivalent else INCORRECT,
                     explanation=result.message, metadata=metadata)

    async def score(state: TaskState, target: Target) -> Score:
        return await run_sync(grade, state.output.completion, target)

    return score
