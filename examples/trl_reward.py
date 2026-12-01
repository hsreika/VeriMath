"""Pass make_reward() in reward_funcs and add a ground_truth string column."""
from collections.abc import Callable
from verimath import Result, VerificationError, Verifier


def default_ungraded(result: Result) -> float | None:
    if result.side == "expected" or result.status in {
        "timeout", "resource_limit_exceeded", "cancelled", "internal_execution_failure"
    }:
        raise RuntimeError(f"reward verification failed ({result.side}): {result.message}")
    return None


def make_reward(on_ungraded: Callable[[Result], float | None] = default_ungraded):
    verifier = Verifier(completion=True)

    def reward(completions, ground_truth, **kwargs) -> list[float | None]:
        pairs = []
        for answer, completion in zip(ground_truth, completions, strict=True):
            if isinstance(completion, list):
                if not completion or completion[-1].get("role") != "assistant":
                    raise ValueError("expected a final assistant message")
                completion = completion[-1]["content"]
            pairs.append((answer, completion))
        scores = []
        for start in range(0, len(pairs), 4096):
            chunk = pairs[start:start + 4096]
            try:
                results = verifier.verify_batch(chunk)
            except VerificationError as error:
                scores.extend(on_ungraded(error.result) for _ in chunk)
                continue
            for result in results:
                decision = result.equivalent
                scores.append(on_ungraded(result) if decision is None else float(decision))
        return scores

    return reward
