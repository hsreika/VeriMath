import { once } from "node:events";
import { createInterface } from "node:readline";
import { verify } from "../dist/node/verimath.js";

// Read JSON Lines containing id, expected and actual from standard input.
const input = createInterface({ input: process.stdin, crlfDelay: Infinity });
let line = 0;
for await (const text of input) {
    line++;
    const { id, expected, actual } = JSON.parse(text);
    const result = verify(expected, actual, "gsm8k");
    const output = JSON.stringify({ line, id, result }) + "\n";
    if (!process.stdout.write(output)) await once(process.stdout, "drain");
}
