"""The GSM8K wire formats, source offsets, exact arithmetic and reward policy."""
import json
import subprocess
import sys

import pytest

from verimath import Verifier, VerificationError
from verimath.trl import make_reward, make_reward_from_columns


def test_reference_formats_and_model_rewards():
    g = Verifier(extraction="gsm8k")
    reference = "Total follows.\n#### -1,234.500"
    key = g.prepare(reference)
    good = "Intermediate result: 9.\r\nA:\t-1234.5\r\n"
    near = "#### -1,234.5000000000000001"
    incomplete = "I estimated -1234.5"
    assert key.verify(good).equivalent is True
    assert key.verify(near).equivalent is False
    for other in ["-1234.5", "A: -1234.50"]:
        assert key.compare(g.prepare(other)).equivalent is True
    pairs = [(reference, good), ("A: -1,234.5", near), ("-1234.5", incomplete)]
    assert [r.equivalent for r in g.verify_batch(pairs)] == [True, False, None]
    assert make_reward(extraction="gsm8k")([b for _, b in pairs], [a for a, _ in pairs]) == [1.0, 0.0, None]
    assert make_reward_from_columns()([good, "B"], [reference, "B"],
                                      extraction=["gsm8k", None], choices=[None, "AB"]) == [1.0, 1.0]
    assert Verifier(completion=True).verify(reference, good).side == "expected"
    assert g.verify("1", "<think>#### 2</think>\n#### +1.00").equivalent is True


def test_whole_marker_and_reference_diagnostics():
    g = Verifier(extraction="gsm8k")
    for raw in ("", "1", "work #### 1", "A:1", "##### 1", "#### 1\nso 2", "#### 1\nA: 1",
                "A: 1\n#### 2", "~~~\nA: 1", "#### 1/1", "#### 1e0", "#### 1 unit", "#### NaN",
                "#### 1.2.3", "#### 1.", "#### 1,23", "#### 12,34,567", "#### 1234,567",
                "#### 1,000.1,00", "#### ,123", "#### 1,,000", "#### １２"):
        assert g.verify("1", raw).equivalent is None, raw
    for value in ("1,000", "+003,012,001.50", "-.012", ".5", "-0.0000"):
        assert g.verify(value.replace(",", ""), "#### " + value).equivalent is True
    source = "計算\nA: 2\n#### 1"
    bad = g.verify("1", source)
    assert (bad.side, bad.status, bad.offset) == ("actual", "inconclusive", source.encode().index(b"####"))
    broken = "計算\n#### 1,20"
    for result, side in [(g.verify("1", broken), "actual"), (g.verify(broken, "A: 1"), "expected")]:
        assert (result.side, result.status, result.offset) == (side, "parse_failure", broken.encode().index(b"1"))
    with pytest.raises(VerificationError):
        g.prepare(broken)
    with pytest.raises(RuntimeError, match="expected"):
        make_reward(extraction="gsm8k")(["A: 1"], [broken])


def test_numeric_limits_and_cli(tmp_path):
    grouped = "計算\nA: -1,024"
    r = Verifier(extraction="gsm8k", bits=10).verify("1", grouped)
    assert (r.status, r.offset) == ("resource_limit_exceeded", grouped.encode().index(b"1"))
    assert Verifier(extraction="gsm8k", tokens=1).verify("1", "A: -1").status == "resource_limit_exceeded"
    assert Verifier(extraction="gsm8k", input_bytes=16).verify("1", "x"*16 + "\nA: 1").status == "resource_limit_exceeded"
    assert Verifier(extraction="gsm8k", abs_tol=".01").verify("2", "A: 2.01").equivalent is True
    cmd = [sys.executable, "-Im", "verimath"]
    result = subprocess.run([*cmd, "--gsm8k", "#### 50", "work\nA: 50"], capture_output=True, check=True, cwd=tmp_path)
    assert json.loads(result.stdout)["status"] == "equivalent"
    records = [dict(expected="#### 10", actual="A: 11", extraction="gsm8k"),
               dict(expected="3", actual="1+2", extraction="strict")]
    path = tmp_path / "rows.jsonl"
    path.write_text("\n".join(map(json.dumps, records)), encoding="utf8")
    run = subprocess.run([*cmd, "batch", "--workers", "2", str(path)], capture_output=True, check=True)
    assert [json.loads(s)["result"]["status"] for s in run.stdout.splitlines()] == ["not_equivalent", "equivalent"]
