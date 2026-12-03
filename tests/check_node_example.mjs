// Run from a consumer project with the package installed and node-gsm8k.mjs beside it.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync, unlinkSync, writeFileSync } from "node:fs";

const guide = readFileSync(new URL("../docs/node.md", import.meta.url), "utf8");
const [example] = guide.matchAll(/^~~~jsonl\r?\n([\s\S]*?)^~~~$/gm);
assert.ok(example, "Expected a JSONL input in the Node guide");
const input = example[1];
const fromStdin = execFileSync(process.execPath, ["node-gsm8k.mjs"], { input, encoding: "utf8" });
const rows = fromStdin.trimEnd().split("\n").map(line => JSON.parse(line));
assert.deepEqual(rows.map(row => [row.line, row.id, row.result.equivalent]),
                 [[1, "a", true], [2, "b", false], [3, "c", null]]);

const filename = "model responses.jsonl";
writeFileSync(filename, input, { flag: "wx" });
try {
    const fromFile = execFileSync(process.execPath, ["node-gsm8k.mjs", filename], { encoding: "utf8" });
    assert.equal(fromFile, fromStdin);
} finally {
    unlinkSync(filename);
}
console.log("The installed package graded all three documented responses from a file and standard input.");
