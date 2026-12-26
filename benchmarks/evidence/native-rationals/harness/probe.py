"""Build an isolated Rust experiment. Never patches the original worktree."""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent
src = Path(sys.argv[1]).resolve()
assert src in (ROOT / "baseline", ROOT / "versions/engine")
name = sys.argv[2]
mode = sys.argv[3]
stage = ROOT / "probes" / name / mode
stage.mkdir(parents=True, exist_ok=False)
scratch = ROOT / ("isolate-" + mode + "-" + name)
scratch.mkdir()
for part in ("Cargo.toml", "Cargo.lock", "LICENSE", "README.md"):
    shutil.copyfile(src / part, scratch / part)
for part in ("src", "docs", "fixtures", "bindings", "bindings-node", "benches"):
    # Source-only copy for private instrumentation. Ignore build outputs.
    for f in (src / part).rglob("*"):
        if f.suffix not in (".rs", ".toml", ".json", ".md") or "node_modules" in f.parts:
            continue
        dest = scratch / f.relative_to(src)
        if not dest.exists() or f.read_bytes() != dest.read_bytes():
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(f, dest)


def edit(path, before, after):
    p = scratch / path
    body = p.read_text(encoding="utf-8")
    assert body.count(before) == 1, (path, before)
    p.write_bytes(body.replace(before, after).encode())


if mode == "profile":
    labels = []
    for mod, names in {
        "lib": "prepare_inner parse_candidate compare_candidate",
        "parser": "lex_expression parse answer",
        "parser/collection": "integer_key ordered_integers",
        "units": "peel",
        "extraction": "extract written_fields without_reasoning extract_visible completion_boxes boxed_completion check_code_fences check_final_history scan_declarations may_introduce_record qualified_intro strict assignment_display choice_declaration_history math_declaration_history record_prefix restated_box unbox",
        "extraction/choices": "conflicting_statement conflicting_link qualified_history unambiguous_history",
        "extraction/binding": "check_history check_scalar_history scalar_label",
        "extraction/calculation": "check_arithmetic",
        "algebra": "decimal product quotient",
    }.items():
        p = scratch / "src" / (mod + ".rs")
        body = p.read_text(encoding="utf-8")
        for fn in names.split():
            hits = list(re.finditer(r"\bfn " + fn + r"\b[^{]+\{", body))
            assert len(hits) == 1, (mod, fn, len(hits))
            idx = hits[0].end()
            body = (
                body[:idx]
                + f"\n    let _meter = crate::opt_probe::Span::new({len(labels)});\n"
                + body[idx:]
            )
            labels.append(fn)
        p.write_bytes(body.encode())
    body = (
        (ROOT / "profile.rs").read_text(encoding="utf-8").replace("LABELS_GO_HERE", json.dumps(labels))
    )
elif mode in ("arithmetic", "alloc", "stress", "transitions"):
    body = (ROOT / (mode + ".rs")).read_text(encoding="utf-8")
    if (src / "src/rational.rs").exists():
        with (scratch / "src/rational.rs").open("a") as extra:
            extra.write(
                "\nimpl Q { pub(crate) fn is_inline(&self) -> bool { matches!(self.0,Repr::Small(..)) } pub(crate) fn short(&self)->Option<(i64,u64)>{ if let Repr::Small(a,b)=self.0 {Some((a,b.get()))} else {None} } }\n"
            )
    else:
        edit("src/algebra.rs", "fn small_ratio(", "pub(crate) fn small_ratio(")
    if name == "raw":
        # Use generic num-rational operators, bypassing the baseline product shortcut.
        assert mode == "arithmetic" and src == ROOT / "baseline"
        body = re.sub(
            r"crate::algebra::small_ratio\(.*?unwrap_or_else\(\|\|\s*(x\s*[*/]\s*y)\)",
            r"\1",
            body,
            flags=re.DOTALL,
        )
        assert "small_ratio" not in body
    if mode == "transitions":
        for i, (method, flag) in enumerate([("sum", "subtract"), ("product", "divide")]):
            head = f"fn {method}(&self, rhs: &Self, {flag}: bool) -> Self {{"
            edit(
                "src/rational.rs",
                head,
                head
                + f"""
        let answer=self.unmetered_{method}(rhs,{flag});
        crate::opt_probe::measure({2 * i}+usize::from({flag}),self,rhs,answer)
    }}
    """
                + head.replace("fn ", "fn unmetered_"),
            )
    if mode == "alloc":
        common = (
            (ROOT / "arithmetic.rs")
            .read_text()
            .split("fn kernel(")[0]
            .split("const HYBRID: bool = false;")[1]
        )
        body = (
            body
            + "\nuse crate::algebra::Q;\nuse num_bigint::BigInt;\nuse num_integer::Integer;\nuse num_traits::{One,ToPrimitive};\n"
            + common
        )
        if not (src / "src/rational.rs").exists():
            body = re.sub(r"/\* hybrid-only \*/.*?/\* end-hybrid \*/", "", body, flags=re.DOTALL)
        else:
            body = re.sub(r"/\* old-only \*/.*?/\* end-old \*/", "", body, flags=re.DOTALL)
        edit("Cargo.toml", "[dependencies]\n", '[dependencies]\nallocation-counter = "0.8.1"\n')
    if (src / "src/rational.rs").exists():
        body = re.sub(r"/\* old-only \*/.*?/\* end-old \*/", "", body, flags=re.DOTALL)
        body = body.replace("const HYBRID: bool = false;", "const HYBRID: bool = true;")
        body = body.replace("/* hybrid-only */", "").replace("/* end-hybrid */", "")
    else:
        body = re.sub(r"/\* hybrid-only \*/.*?/\* end-hybrid \*/", "", body, flags=re.DOTALL)
else:
    raise RuntimeError(mode)
(scratch / "src/opt_probe.rs").write_bytes(body.encode())
with (scratch / "src/lib.rs").open("ab") as lib:
    lib.write(b"\nmod opt_probe;\npub use opt_probe::run as run_probe;\n")
(scratch / "src/bin/timing.rs").write_text("fn main() { verimath::run_probe(); }\n")
target = ROOT / ("probe-target-" + mode)
env = dict(os.environ, CARGO_TARGET_DIR=str(target))
with (stage / "build.log").open("w") as f:
    done = subprocess.run(
        ["cargo", "build", "--release", "--locked", "--offline", "--bin", "timing", "-j", "6"],
        cwd=scratch,
        env=env,
        stdout=f,
        stderr=subprocess.STDOUT,
        check=False,
    )
if done.returncode:
    print((stage / "build.log").read_text()[-3000:])
    sys.exit(done.returncode)
shutil.copy2(target / "release" / "timing.exe", stage / "timing.exe")
print(stage)
