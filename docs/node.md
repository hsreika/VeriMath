# Grade an answer in Node.js

Download `verimath-node-0.1.0-rc.52.tgz` from a successful main build while signed in to GitHub. In a project using Node.js 22 or later, run the command below from the directory containing the download. The package includes the Rust engine and TypeScript declarations and has zero runtime package dependencies. [Node.js builds](https://github.com/hsreika/VeriMath/actions/workflows/node.yml?query=branch%3Amain)

~~~sh
npm install ./verimath-node-0.1.0-rc.52.tgz
~~~

Save this as `grade.mjs` and run `node grade.mjs`.

~~~js
import { verify } from "verimath-node";

for (const candidate of [".5", "2", "I am unsure"]) {
    const { equivalent, status } = verify("1/2", candidate);
    console.log(candidate, equivalent, status);
}
~~~

`equivalent` is `true` for a match, `false` for a mathematical mismatch and `null` when the engine abstains. Keep the last case separate when calculating accuracy. Pass strings to preserve exact decimal and integer values. CommonJS callers can use `const { verify } = require("verimath-node")`.

### Give a question its own grading rule

`createVerifier` validates a rubric and returns a function you can reuse for many submissions. Here the question asks for an angle and requires an explicit unit.

~~~ts
import { createVerifier } from "verimath-node";

const gradeAngle = createVerifier({ unit: "deg", requireUnit: true });
gradeAngle("60°", "(pi/3) rad").equivalent; // true
gradeAngle("60°", "pi/3").equivalent;       // null

const gradeChoice = createVerifier({ choices: "ABCDE", extraction: "completion" });
gradeChoice("B", "The correct answer is C").equivalent; // false
~~~

Use `absTol: ".01"` for an exact decimal tolerance, `variable: "t"` for a named variable, or `answerType` for a count, interval, tuple, set, ratio or mixed number. TypeScript checks the option combinations and narrows `equivalent` when you inspect `status`. Invalid options throw a `TypeError` when you create the function. Invalid mathematical input produces a verdict. [Supported mathematics](semantics.md) · [Tested TypeScript consumer](https://github.com/hsreika/VeriMath/blob/main/tests/node-types.mts)

### Model completions

The optional third argument selects the extraction rule. The default, `"strict"`, grades an answer directly. Use `"completion"` for worked solutions with a declared answer or a terminal box, `"final_line"` for a required final answer line and `"gsm8k"` for GSM8K's marked numeric answers.

~~~js
const result = verify("#### 1200", "I added the costs.\nA: 1,200.00", "gsm8k");
console.log(result.equivalent); // true
~~~

Each result includes `status`, `message`, `side`, `offset` and `witness`. An offset counts UTF-8 bytes in the indicated operand. A string containing an isolated UTF-16 surrogate yields a diagnostic even when it occurs before a valid final answer. Calls run synchronously and reuse bounded reference caches within the Node worker. For a latency-sensitive server, run the grading loop in a worker thread. Custom resource limits and prepared keys are available in the Python and Rust APIs. [Python guide](python.md) · [Rust guide](rust.md)

### Grade a file of model responses

Save the JSON Lines example as `node-gsm8k.mjs` in the project where you installed `verimath-node`. It reads a file or standard input and writes one JSON verdict per line, preserving each ID. [Download the example](https://raw.githubusercontent.com/hsreika/VeriMath/main/examples/node-gsm8k.mjs)

For example, save these three rows as `responses.jsonl`.

~~~jsonl
{"id":"a","expected":"#### 3","actual":"A: 3"}
{"id":"b","expected":"#### 3","actual":"A: 4"}
{"id":"c","expected":"#### 3","actual":"I considered 3."}
~~~

~~~sh
node node-gsm8k.mjs responses.jsonl
~~~

The `equivalent` values are `true`, `false` and `null`. The third response contains the right number but has no marked final answer. Omit the filename to read a stream from another process.

### Build from source

From a checkout with Node.js and Rust installed, run these commands. The build uses the wasm-bindgen version pinned in Cargo.lock. Its official prebuilt binary can also be placed on PATH. [wasm-bindgen release](https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130)

~~~sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
node bindings-node/build.mjs
node --test tests/node.test.mjs
~~~

The resulting `dist/node` directory is the portable bundle. Run `npm pack ./dist/node --pack-destination dist` to create the same installable package format as CI. [AQuA benchmark and recording](../benchmarks/node-rubrics.md) · [GSM8K benchmark](../benchmarks/node-gsm8k.md)
