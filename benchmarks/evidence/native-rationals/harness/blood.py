"""Build the pinned native Blood control and compare every component with Fraction.

The external folder contains primary.git (the upstream bare clone), toolchain
(the extracted Windows Blood release), and llvm (the LLVM 21.1.8 distribution).
Setup never downloads software or modifies an installed compiler.
"""

import operator
import os
import subprocess
import sys
import zipfile
from fractions import Fraction
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
REV = "f3fc22cb0beab5bef698feaf274a7d472deb61af"
SOURCE = "2cd7fb467180ccc58b09ae59291db2d9b3cc9d499c501f676f9e8212449d3bcc"
WORKSPACE = """Workspace {
    toolchain: "0.0.23"
    members: ["app", "pkg/rational"]
}"""
MANIFEST = """Package {
    name: "bench"
    entry: "bench.main"
    caps: [.Env, .Stdio]
    deps: [Dep { name: "rational" }]
}"""
PARITY = r"""priv fn emit_result(i: u64, op: u64, x: rational.Rational) needs { std.sys.Stdio } fails { std.Overflow, std.sys.IoError } {
    let (n,d) = x.to_ratio_i64()?
    std.sys.Stdio.write_out("$i $op $n $d\n")?
}

pub fn main() needs { std.sys.Stdio } fails { std.DivByZero, std.Overflow, std.sys.IoError } {
    let xs = pairs()?
    for i in 0..4096u64 {
        emit_result(i, 0u64, xs[i].left.add(xs[i].right))?
        emit_result(i, 1u64, xs[i].left.sub(xs[i].right))?
        emit_result(i, 2u64, xs[i].left.mul(xs[i].right))?
        emit_result(i, 3u64, xs[i].left.div(xs[i].right)?)?
    }
}
"""


def validate(executable):
    data = subprocess.check_output([executable], text=True).splitlines()
    assert len(data) == 16384
    for i in range(4096):
        a = Fraction((i * 37 + 17) % 257 - 128 or 1, i * 23 % 97 + 2)
        b = Fraction((i * 43 + 29) % 251 - 125 or -1, i * 19 % 89 + 2)
        for j, op in enumerate((operator.add, operator.sub, operator.mul, operator.truediv)):
            result = op(a, b)
            observed = tuple(map(int, data[4 * i + j].split()))
            assert observed == (i, j, result.numerator, result.denominator), observed
    print("16,384 reduced ratios matched Fraction.")


def main(tools):
    folder = HERE / "blood"
    folder.mkdir()
    llvm = tools / "llvm/bin"
    compiler = tools / "toolchain/bin/blood.exe"
    env = dict(
        os.environ,
        BLOOD_CACHE_DIR=str(folder / "cache"),
        BLOOD_TOOLCHAIN="local",
        BLOOD_OFFLINE="1",
        BLOOD_STD_STORE=str(tools / "toolchain/share/blood/std-store"),
        BLOOD_CC=str(llvm / "clang.exe"),
        PATH=str(llvm) + os.pathsep + os.environ["PATH"],
    )
    version = subprocess.check_output([compiler, "--version"], env=env, text=True)
    assert "0.0.23" in version
    assert "21.1.8" in subprocess.check_output([llvm / "clang.exe", "--version"], text=True)
    archive = folder / "rational.zip"
    subprocess.run(
        [
            "git",
            f"--git-dir={tools / 'primary.git'}",
            "archive",
            "--format=zip",
            "-o",
            archive,
            REV,
            "pkg/rational",
            "LICENSE",
            "THIRD-PARTY-NOTICES.md",
        ],
        check=True,
    )
    # Retain the measured driver bytes, including its final blank line.
    program = (HERE / "bench.blood").read_text(encoding="utf8").rstrip() + "\n\r\n"
    assert sha256(program.encode()).hexdigest() == SOURCE
    parity = program.split("pub fn main()")[0] + "\n\n" + PARITY + "\r\n"
    for kind, source, name in [
        ("comparison-parity", parity, "parity.exe"),
        ("comparison", program, "bench.exe"),
    ]:
        path = folder / kind
        (path / "app").mkdir(parents=True)
        with zipfile.ZipFile(archive) as z:
            z.extractall(path)
        (path / "app/main.blood").write_bytes(source.encode())
        (path / "workspace.blood").write_bytes((WORKSPACE + "\r\n").encode())
        (path / "app/package.blood").write_bytes((MANIFEST + "\r\n").encode())
        subprocess.run(["git", "init", "-q"], cwd=path, check=True)
        subprocess.run(
            [compiler, "build", "bench.main", "--release", "-o", name], env=env, cwd=path, check=True
        )
        if name == "parity.exe":
            validate(path / name)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
