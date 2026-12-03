import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { performance } from "node:perf_hooks";

const { createVerifier, inspect } = createRequire(import.meta.url)(resolve(process.argv[2]));
const rows = JSON.parse(readFileSync(0, "utf8"));
const graders = new Map();
const plan = rows.map(({ variable, key, actual }) => {
    const options = { variable, extraction: "completion" };
    if (!graders.has(variable)) graders.set(variable, createVerifier(options));
    return { options, key, actual, grade: graders.get(variable) };
});

const verifyAll = () => plan.map(({ grade, key, actual }) => grade(key, actual));
const inspectAll = () => plan.map(({ options, key, actual }) => inspect(key, actual, options));
const grades = verifyAll();
const inspections = inspectAll();
for (const [i, { counterexample, ...grade }] of inspections.entries()) {
    assert.deepEqual(grade, grades[i], rows[i].id);
}
const samples = { verify: [], inspect: [] };
const methods = [["verify", verifyAll, grades], ["inspect", inspectAll, inspections]];
for (let trial = 0; trial < 31; trial++) {
    for (const [name, run, expected] of methods) {
        const start = performance.now();
        const results = run();
        const elapsed = performance.now() - start;
        assert.deepEqual(results, expected);
        samples[name].push(elapsed);
    }
    methods.reverse();
}
console.log(JSON.stringify({ node: process.version, inspections, samples_ms: samples }));
