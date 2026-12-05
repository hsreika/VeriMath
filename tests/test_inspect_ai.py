"""Optional integration tests exercise Inspect's own log, CLI, and metric reducer."""
import asyncio
from hashlib import sha256
import math
from pathlib import Path
import subprocess
import sys
from types import SimpleNamespace

import pytest

pytest.importorskip("inspect_ai")
from inspect_ai import Task, eval as run_eval
from inspect_ai.dataset import Sample
from inspect_ai.log import read_eval_log
from inspect_ai.model import ModelOutput, get_model
from inspect_ai.scorer import Target, exact
from inspect_ai.solver import generate

from verimath.inspect_ai import math_answer


def grade(expected, actual, **options):
    state = SimpleNamespace(output=SimpleNamespace(completion=actual))
    return asyncio.run(math_answer(**options)(state, Target(expected)))


def test_multivariate_score():
    assert grade("x+y", "y+x", variables="x,y").value == "C"
    assert math.isnan(grade("y", "(x*y)/x", variables="x,y").value)


def test_named_assignment_score():
    assert grade("p=1,q=0", "q=0,p=1", assignments="p,q").value == "C"
    assert math.isnan(grade("p=1,q=0", "p=1", assignments="p,q").value)


def test_alternative_keys_and_diagnostics():
    score = grade(["0", "1/2"], r"Final answer: \boxed{0.5}")
    assert score.value == "C" and score.metadata["reference_index"] == 2
    assert grade(["1", "2"], "3").value == "I"
    for keys, index in [(["0", "x<1"], 2), (["x<1", "0"], 1)]:
        unresolved = grade(keys, "1")
        assert math.isnan(unresolved.value) and unresolved.reason == "inconclusive"
        assert unresolved.metadata["reference_index"] == index
    assert grade(["x<1", "1"], "1").value == "C"
    undecided = grade("4", "x/x")
    assert math.isnan(undecided.value)
    assert undecided.reason == "unsupported_expression"
    assert undecided.metadata["side"] == "actual"
    assert grade("1", "1.001", abs_tol=".001").value == "C"
    assert grade("B", "(C)", choices="ABCD").value == "I"


def test_reference_and_operational_errors():
    with pytest.raises(ValueError, match="reference 2: unsupported_expression"):
        grade(["1", "x/x"], "1")
    with pytest.raises(ValueError, match="at least one reference"):
        grade([], "")
    with pytest.raises(RuntimeError, match="actual: resource_limit_exceeded"):
        grade("1", "123456789", input_bytes=4)


def saved_run(directory, scorer, cases):
    model = get_model("mockllm/model", custom_outputs=[
        ModelOutput.from_content("mockllm/model", actual) for _, actual in cases])
    task = Task(dataset=[Sample(id=i, input=f"Question {i}", target=key)
                         for i, (key, _) in enumerate(cases, 1)],
                solver=generate(), scorer=scorer, name="saved-answers")
    log, = run_eval(task, model=model, log_dir=str(directory), display="none",
                    max_samples=1, fail_on_error=False)
    assert log.status == "success", log.error
    return Path(log.location)


def test_registered_cli_rescores_existing_log(tmp_path):
    original = saved_run(tmp_path, exact(), [(["1", "1/2"], r"\boxed{0.5}"), ("2", "3"),
                                             ("1", "x/x")])
    before = sha256(original.read_bytes()).digest()
    output = tmp_path / "rescored.eval"
    subprocess.run([sys.executable, "-m", "inspect_ai", "score", str(original),
                    "--scorer", "verimath/math_answer", "--model", "mockllm/model",
                    "--action", "append", "--output-file", str(output), "--display", "none"],
                   cwd=tmp_path, check=True, timeout=180)
    assert sha256(original.read_bytes()).digest() == before
    log = read_eval_log(str(output))
    result, = [s for s in log.results.scores if s.scorer == "math_answer"]
    assert result.metrics["accuracy"].value == 0.5
    assert (result.scored_samples, result.unscored_samples) == (2, 1)
    assert all(len(s.scores) == 2 and not s.error for s in log.samples)
    baseline = read_eval_log(str(original))
    assert {s.id: s.scores["exact"].value for s in log.samples} == {
        s.id: s.scores["exact"].value for s in baseline.samples}
    abstention = log.samples[-1].scores[result.name]
    assert math.isnan(abstention.value) and abstention.reason == "unsupported_expression"


def test_invalid_key_remains_a_sample_error(tmp_path):
    log = read_eval_log(str(saved_run(tmp_path, math_answer(), [("1", "1"), ("x/x", "1")])))
    assert log.samples[0].error is None
    assert "reference 1: unsupported_expression" in log.samples[1].error.message
    result, = log.results.scores
    assert result.scored_samples == 1 and result.metrics["accuracy"].value == 1.0
