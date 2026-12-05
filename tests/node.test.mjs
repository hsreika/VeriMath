import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import test from "node:test";
import { createVerifier, inspect, verify } from "../dist/node/verimath.js";
import { rubricVerdict } from "./rubric-verdict.mjs";

const require = createRequire(import.meta.url);
const fixture = name => JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url)));

test("ES modules and CommonJS can use the same portable bundle", () => {
    assert.equal(require("../dist/node").verify, verify);
    assert.deepEqual(verify("1/2", ".5"), {
        status: "equivalent", equivalent: true, message: "identical polynomial coefficients",
        side: null, offset: null, witness: null,
    });
    assert.equal(verify("1", "2").equivalent, false);
    assert.equal(verify("#### 1200", "work\nA: +1,200.00", "gsm8k").equivalent, true);
    assert.equal(verify("3", "work\nFinal answer: 3", "final_line").equivalent, true);
});

test("every shared math contract matches the expected decision", () => {
    for (const row of fixture("contract")) {
        const result = verify(row.expected, row.actual, row.completion ? "completion" : "strict");
        assert.equal(result.status, row.status, row.reason);
        const decision = { equivalent: true, not_equivalent: false }[row.status] ?? null;
        assert.equal(result.equivalent, decision, row.reason);
    }
});

test("inspection preserves verdicts and returns exact points for solution-set differences", () => {
    const options = { variable: "t", extraction: "completion" };
    const grade = createVerifier(options);
    for (const [expected, actual, point] of [
        ["t <= -1/5", "Work\nFinal answer: t < -1/5", { variable: "t", value: "-1/5", in_expected: true, in_actual: false }],
        ["t < 9007199254740993", "t <= 9007199254740993", { variable: "t", value: "9007199254740993", in_expected: false, in_actual: true }],
        ["t <= 0", "0 >= t", null],
        ["1", "2", null],
        ["1", "\uD800", null],
        ["?", "\uDC00", null],
        ["1", "x".repeat(65537), null],
    ]) {
        const { counterexample, ...verdict } = inspect(expected, actual, options);
        assert.deepEqual(verdict, grade(expected, actual));
        assert.deepEqual(counterexample, point);
    }
    assert.equal(inspect("x < 2", "x <= 2").counterexample.value, "2");
    assert.throws(() => inspect("1", null), TypeError);
    assert.throws(() => inspect("1", "1", { requirUnit: true }), TypeError);
});

test("every completion and heading fixture uses the declared question rules", () => {
    const graders = new Map();
    for (const row of [...fixture("completions"), ...fixture("answer-headings")]) {
        for (const policy of ["completion", "final_line"]) {
            const options = { extraction: policy, choices: row.choices };
            const key = JSON.stringify(options);
            if (!graders.has(key)) graders.set(key, createVerifier(options));
            assert.equal(graders.get(key)(row.expected, row.actual).equivalent, row[policy], row.id);
        }
    }
});

test("question-specific grades agree with the reviewed CLI corpus", () => {
    for (const file of ["grading-rubrics.jsonl", "greek-variables.jsonl", "assignments.jsonl", "rational-functions.jsonl", "multivariate.jsonl", "complex.jsonl", "logarithms.jsonl", "finite-set-operations.jsonl", "boxed-operands.jsonl", "inverse-trig.jsonl", "periodic.jsonl", "marked-angles.jsonl", "tuple-sets.jsonl", "choice-conclusions.jsonl", "listed-sets.jsonl", "polynomial-definitions.jsonl", "binary-answers.jsonl", "cartesian-lines.jsonl", "marked-percentages.jsonl", "named-affine.jsonl", "statement-choices.jsonl", "matrices.jsonl", "measured-quantities.jsonl", "exponential-values.jsonl", "named-polynomials.jsonl", "named-systems.jsonl"]) {
        const input = readFileSync(new URL("../examples/" + file, import.meta.url), "utf8");
        for (const line of input.trimEnd().split("\n")) {
            const row = JSON.parse(line);
            assert.equal(rubricVerdict(createVerifier, row), row.expected_decision, row.id);
        }
    }
});

test("a reusable rubric keeps units, tolerance and answer types local to the question", () => {
    const angle = createVerifier({ unit: "deg", requireUnit: true });
    assert.equal(angle("60°", "(pi/3) rad").equivalent, true);
    assert.equal(angle("60°", "pi/3").equivalent, null);
    const area = createVerifier({ unit: "square centimeters", requireUnit: true });
    assert.equal(area("1", "100 mm²").equivalent, true);
    assert.equal(area("1", "1 cm").equivalent, false);
    const volume = createVerifier({ unit: "L", requireUnit: true });
    assert.equal(volume("1", "1000 cm³").equivalent, true);
    assert.equal(volume("1", "1000 cm²").equivalent, false);
    const speed = createVerifier({ unit: "km/h", requireUnit: true });
    assert.equal(speed("72", "20 metres per second").equivalent, true);
    assert.equal(speed("72", "72").equivalent, null);
    assert.equal(createVerifier({ unit: "m", absTol: ".01" })("1", "101 cm").equivalent, true);
    assert.equal(createVerifier({ absTol: ".01" })("1", "1.01001").equivalent, false);
    assert.equal(createVerifier({ answerType: "mixed_number", unit: "h" })("1 3/4", "105 min").equivalent, true);
    assert.equal(createVerifier({ answerType: "interval", variable: "t" })("(0,1)", "0<t<1").equivalent, true);
    assert.equal(createVerifier({ answerType: "ratio" })("4:6", "2:3").equivalent, true);
    assert.equal(createVerifier({ answerType: "set" })("{1,2}", "{2,1}").equivalent, true);
    assert.equal(createVerifier({ answerType: "tuple" })("(1,2)", "(2,1)").equivalent, false);
    assert.deepEqual(createVerifier()("1", "!"), verify("1", "!"));
    assert.equal(angle("60°", "pi/3").equivalent, null);
});

test("invalid or misspelled options fail while constructing the grader", () => {
    for (const options of [null, [], new Map(), 4, { unit: "deg", requireUnti: true },
        { unit: "deg", requireUnit: 1 }, { choices: "ABCDE", variable: "x" },
        { choices: "ABB" }, { absTol: 0.1 }, { variable: "ab" }, { extraction: null },
        { unit: "days", answerType: "tuple" }, { requireUnit: true }]) {
        assert.throws(() => createVerifier(options), TypeError);
    }
    const options = Object.assign(Object.create(null), { choices: "ABC" });
    assert.equal(createVerifier(options)("A", "B").equivalent, false);
});

test("unpaired surrogates abstain before extraction and preserve reference-first diagnostics", () => {
    const graders = [createVerifier({ extraction: "completion" }), (a, b) => verify(a, b, "completion")];
    for (const grade of graders) {
        for (const broken of ["\uD800", "\uDC00", "\uDC00\uD800"]) {
            const text = broken + "\nFinal answer: 3";
            assert.deepEqual(grade("3", text), {
                status: "parse_failure", equivalent: null, message: "string contains an unpaired Unicode surrogate",
                side: "actual", offset: null, witness: null,
            });
            assert.equal(grade("?", text).side, "expected");
            assert.equal(grade(broken, text).side, "expected");
        }
        assert.equal(grade("3", "😀\nFinal answer: 3").equivalent, true);
        assert.equal(grade("3", "\uFFFD\nFinal answer: 3").equivalent, true);
        assert.equal(grade("3", "😀".repeat(32_768) + "\uD800").status, "parse_failure");
        assert.equal(grade("3", "x".repeat(65_536) + "\uD800").status, "resource_limit_exceeded");
    }
});

test("wrong argument types fail explicitly and malformed mathematics gets a verdict", () => {
    for (const invalid of [undefined, null, 3, false, {}, ["3"]]) {
        assert.throws(() => verify(invalid, "3"), TypeError);
        assert.throws(() => verify("3", invalid), TypeError);
    }
    for (const invalid of [null, 0, true, "", "gsm8k-extra"]) {
        assert.throws(() => verify("1", "1", invalid), TypeError);
    }
    const result = verify("3", "π + ☃");
    assert.equal(result.equivalent, null);
    assert.equal(result.side, "actual");
    assert.equal(result.offset, Buffer.byteLength("π + "));
});

test("oversized UTF-8 and UTF-16 operands preserve the core diagnostic and side", () => {
    for (const large of ["x".repeat(1_000_000), "π".repeat(32_769), "😀".repeat(16_385)]) {
        assert.equal(verify("1", large).status, "resource_limit_exceeded");
        assert.equal(verify(large, large).side, "expected");
        assert.equal(verify("?", large).side, "expected");
    }
    assert.equal(verify("1", "1" + " ".repeat(65_535)).equivalent, true);
});

test("the engine enforces its cooperative deadline with the Node clock", () => {
    // Exercise a deadline deterministically in an isolated process.
    const script = `
        let ms = 0;
        Object.defineProperty(globalThis, "performance", { value: { now: () => ms += 500 } });
        const { verify } = require("./dist/node");
        console.log(JSON.stringify(verify("1", "1")));
    `;
    const result = JSON.parse(execFileSync(process.execPath, ["-e", script], {
        cwd: new URL("../", import.meta.url),
    }));
    assert.equal(result.status, "timeout");
    assert.equal(result.equivalent, null);
});
