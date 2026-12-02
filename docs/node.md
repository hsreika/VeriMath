# Grade an answer in Node.js

Download the `verimath-node` artifact from a successful main build while signed in to GitHub. Extract its contents into a folder called `verimath-node` next to your script. The bundle includes the Rust engine, a CommonJS entry point and TypeScript declarations. Node.js is the only runtime dependency. [Node.js builds](https://github.com/hsreika/VeriMath/actions/workflows/node.yml?query=branch%3Amain)

Save this as `grade.mjs` and run `node grade.mjs`.

~~~js
import { verify } from "./verimath-node/verimath.js";

for (const candidate of [".5", "2", "I am unsure"]) {
    const { equivalent, status } = verify("1/2", candidate);
    console.log(candidate, equivalent, status);
}
~~~

`equivalent` is `true` for a match, `false` for a mathematical mismatch and `null` when the engine abstains. Keep the last case separate when calculating accuracy. Pass strings to preserve exact decimal and integer values. CommonJS callers can use `const { verify } = require("./verimath-node")`.

### Model completions

The optional third argument selects the extraction rule. The default, `"strict"`, grades an answer directly. Use `"completion"` for worked solutions with a declared answer or a terminal box, `"final_line"` for a required final answer line and `"gsm8k"` for GSM8K's marked numeric answers.

~~~js
const result = verify("#### 1200", "I added the costs.\nA: 1,200.00", "gsm8k");
console.log(result.equivalent); // true
~~~

Each result includes `status`, `message`, `side`, `offset` and `witness`. An offset counts UTF-8 bytes in the indicated operand. Calls run synchronously and reuse bounded reference caches within the Node worker. For a dataset, reuse the imported function in a loop. For a latency-sensitive server, run the grading loop in a worker thread. This entry point uses the default mathematical domain and resource limits. Declared units, choice labels, custom limits and prepared keys are available in the Python and Rust APIs. [JSON Lines example](../examples/node-gsm8k.mjs) · [Python guide](python.md) · [Rust guide](rust.md)

### Build from source

From a checkout with Node.js and Rust installed, run these commands. The build uses the wasm-bindgen version pinned in Cargo.lock. Its official prebuilt binary can also be placed on PATH. [wasm-bindgen release](https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130)

~~~sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
node bindings-node/build.mjs
node --test tests/node.test.mjs
~~~

The resulting `dist/node` directory is the portable bundle. Copy the whole directory or run `npm install /path/to/dist/node` inside a consuming project and import `verify` from `"verimath-node"`. [Full-dataset comparison and recording](../benchmarks/node-gsm8k.md)
