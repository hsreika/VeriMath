import { once } from "node:events";
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { verify } from "verimath-node";

// Each JSON line supplies id, expected and actual.
if (process.argv.length > 3) throw new Error("Usage: node node-gsm8k.mjs [responses.jsonl]");
const source = process.argv[2] === undefined ? process.stdin : createReadStream(process.argv[2]);
const input = createInterface({ input: source, crlfDelay: Infinity });
let line = 0;
for await (const text of input) {
    line++;
    const { id, expected, actual } = JSON.parse(text);
    const result = verify(expected, actual, "gsm8k");
    const output = JSON.stringify({ line, id, result }) + "\n";
    if (!process.stdout.write(output)) await once(process.stdout, "drain");
}
