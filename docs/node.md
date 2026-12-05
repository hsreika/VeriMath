# Grade an answer in Node.js

Install [VeriMath v0.1.0 from npm](https://www.npmjs.com/package/verimath/v/0.1.0) in your Node.js 22 or later project. It includes its WebAssembly engine and TypeScript declarations and has zero runtime package dependencies.

~~~sh
npm install verimath
~~~

Save this as `grade.mjs` and run `node grade.mjs`.

~~~js
import { verify } from "verimath";

for (const candidate of [".5", "2", "I am unsure"]) {
    const { equivalent, status } = verify("1/2", candidate);
    console.log(candidate, equivalent, status);
}
~~~

`equivalent` is `true` for a match, `false` for a mathematical mismatch and `null` when the engine abstains. Keep the last case separate when calculating accuracy. Pass strings to preserve exact decimal and integer values. CommonJS callers can use `const { verify } = require("verimath")`.

### Give a question its own grading rule

`createVerifier` validates a rubric and returns a function you can reuse for many submissions. Here the question asks for an angle and requires an explicit unit.

~~~ts
import { createVerifier } from "verimath";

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

Save the JSON Lines example as `node-gsm8k.mjs` in the project where you installed `verimath`. It reads a file or standard input and writes one JSON verdict per line, preserving each ID. [Download the example](https://raw.githubusercontent.com/hsreika/VeriMath/main/examples/node-gsm8k.mjs)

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

### Find a point where two solutions differ

v0.1.0 includes `inspect(expected, actual, options?)`. It accepts the same options as `createVerifier`.

~~~ts
import { inspect } from "verimath";

const result = inspect("t < 2/3", "t <= 2/3", { variable: "t" });
console.log(result.counterexample);
// { variable: "t", value: "2/3", in_expected: false, in_actual: true }
~~~

The point is an exact rational string. Here the submission includes the endpoint and the answer key excludes it. The result carries the usual verdict fields. `counterexample` is `null` when the engine has no solution-set point to report, including for equal answers, scalar mismatches and ungraded inputs. In v0.2.0, a difference confined to irrational boundary points also has no rational counterexample. [Field checks and timing](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/membership-witness.md#javascript-and-the-browser-checker)

### Build from source

From a checkout with Node.js and Rust installed, run these commands. The build uses the wasm-bindgen version pinned in Cargo.lock. Its official prebuilt binary can also be placed on PATH. [wasm-bindgen release](https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130)

~~~sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
node bindings-node/build.mjs
node --test tests/node.test.mjs
~~~

The resulting `dist/node` directory is the portable bundle. Run `npm pack ./dist/node --pack-destination dist`, then run `npm install /path/to/verimath-0.1.1.tgz` from your Node project using the path to the archive. [AQuA benchmark and recording](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/node-rubrics.md) · [GSM8K benchmark](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/node-gsm8k.md)
