import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import test from "node:test";
import { verify } from "../dist/node/verimath.js";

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

test("mathematical completion and heading fixtures keep abstentions", () => {
    for (const row of [...fixture("completions"), ...fixture("answer-headings")]) {
        if (row.choices) continue; // The Node entry point grades mathematical expressions.
        for (const policy of ["completion", "final_line"]) {
            assert.equal(verify(row.expected, row.actual, policy).equivalent, row[policy], row.id);
        }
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
