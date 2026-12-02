"""Exercise both launchers from outside the source checkout after wheel installation."""
import json
import shutil
import subprocess
import sys
import sysconfig

import pytest
from verimath import Verifier


@pytest.fixture(params=["module", "console"])
def command(request):
    if request.param == "module":
        return [sys.executable, "-I", "-m", "verimath"]
    # Resolve the script belonging to this interpreter, even when a standalone
    # cargo-installed verimath is also on PATH.
    exe = shutil.which("verimath", path=sysconfig.get_path("scripts"))
    assert exe is not None, "the Python package did not install a console script"
    return [exe]


@pytest.mark.parametrize("completion,expected,actual,code", [
    (False, "-1/2", "-0.5", 0),
    (False, "x!=0", r"(-\infty,0) \cup (0,\infty)", 0),
    (False, "1", "2", 1),
    (False, "1", "1+", 2),
    (True, "6", r"Final: $\boxed{2 \times 3}$.", 0),
    (True, "3", r"Final: $2 \times \boxed{3}$.", 2),
])
def test_installed_cli(command, tmp_path, completion, expected, actual, code):
    flags = ["--completion"] if completion else []
    out = subprocess.run([*command, *flags, expected, actual], cwd=tmp_path,
                         capture_output=True, text=True, timeout=30)
    assert (out.returncode, out.stderr) == (code, "")
    result = Verifier(completion=completion).verify(expected, actual)
    assert json.loads(out.stdout) == {
        key: getattr(result, key) for key in ("status", "message", "side", "offset", "witness")
    }


def test_cli_help_and_usage(command, tmp_path):
    help_text = subprocess.run([*command, "--help"], cwd=tmp_path, capture_output=True,
                               text=True, check=True, timeout=30)
    assert "--completion" in help_text.stdout
    assert "Example:" in help_text.stdout
    bad = subprocess.run([*command, "1"], cwd=tmp_path, capture_output=True, text=True, timeout=30)
    assert bad.returncode == 2 and bad.stdout == "" and "EXPECTED ACTUAL" in bad.stderr


def test_cli_named_variable(command, tmp_path):
    opts = ["--variable", "t", "--completion"]
    result = subprocess.run([*command, *opts, "t<=1", r"Final: \boxed{(0,1]}."],
                            capture_output=True, text=True, timeout=30, cwd=tmp_path)
    assert result.returncode == 1 and json.loads(result.stdout)["status"] == "not_equivalent"
    invalid = subprocess.run([*command, "--variable", "tt", "1", "1"], cwd=tmp_path,
                             capture_output=True, text=True, timeout=30)
    assert invalid.returncode == 2 and "variable" in invalid.stderr and not invalid.stdout


def test_cli_choice_mode(command, tmp_path):
    args = [*command, "--choices", "ABCD", "--completion", "B", "Final answer: C"]
    answer = subprocess.run(args, cwd=tmp_path, capture_output=True, text=True, timeout=30)
    assert answer.returncode == 1 and json.loads(answer.stdout)["message"] == "different option labels"
