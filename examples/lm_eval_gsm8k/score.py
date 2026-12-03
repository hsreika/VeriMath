"""Score one raw GSM8K response for EleutherAI's evaluation harness."""
from verimath import Verifier

_verifier = Verifier(extraction="gsm8k", workers=1)


def process_results(doc, results):
    response, = results
    result = _verifier.verify(doc["answer"], response)
    if result.status in {"resource_limit_exceeded", "timeout", "cancelled", "internal_execution_failure"}:
        raise RuntimeError(f"{result.side}: {result.status}: {result.message}")
    if result.side == "expected":
        raise ValueError(f"Invalid GSM8K reference: {result.status}: {result.message}")
    return {
        "answer_match": int(result.equivalent is True),
        "answer_mismatch": int(result.equivalent is False),
        "answer_ungraded": int(result.equivalent is None),
    }
