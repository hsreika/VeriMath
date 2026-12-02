import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { resolve } from "node:path";
import { performance } from "node:perf_hooks";

const [modulePath, inputPath, count] = process.argv.slice(2);
const { createVerifier } = createRequire(import.meta.url)(resolve(modulePath));
const { pairs, controls } = JSON.parse(readFileSync(inputPath, "utf8"));
const grade = createVerifier({ choices: "ABCDE", extraction: "completion" });
const gradeMath = createVerifier({ extraction: "completion" });
const fields = v => [v.status, v.equivalent, v.message, v.side, v.offset, v.witness];
const hash = createHash("sha256");
const statuses = {};
for (const [expected, actual] of pairs) {
    const result = grade(expected, actual);
    hash.update(JSON.stringify(fields(result)) + "\n");
    statuses[result.status] = (statuses[result.status] ?? 0) + 1;
}
const seconds = [];
for (let trial = 0; trial < Number(count); trial++) {
    const start = performance.now();
    let matches = 0;
    for (const [expected, actual] of pairs) {
        if (grade(expected, actual).equivalent === true) matches++;
    }
    seconds.push((performance.now() - start) / 1000);
    if (matches !== statuses.equivalent) throw new Error("decision count changed");
}
console.log(JSON.stringify({
    digest: hash.digest("hex"), statuses, seconds,
    controls: controls.map(([key, answer]) => fields(gradeMath(key, answer))),
}));
