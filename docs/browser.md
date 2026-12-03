# Check a math answer in your browser

While signed in to GitHub, open a successful main build, scroll to **Artifacts** and download **verimath-checker.html**. Open the file directly in your browser. It contains the grader and its licenses. Your inputs stay on the device, and you can use it after disconnecting. [Browser builds](https://github.com/hsreika/VeriMath/actions/workflows/node.yml?query=branch%3Amain)

Choose **Angle conversion**. With degrees as the reference unit, the checker accepts `(pi/3) rad` for `60°`. Remove `rad` and choose **Check answer**. The verdict becomes **Needs review** because this question requires an explicit unit. Choose **View result JSON** to inspect the reason and diagnostic location. **Different** means the engine established a mismatch.

![Offline grading of a fraction, a different choice, conflicting declarations and angle answers with and without a unit](../examples/browser-checker.gif)

## Use the grader in a web application

Download **verimath-browser** from the same build and extract its contents into a directory your app serves. Keep `verimath.js` and `verimath_bg.wasm` together. The archive also includes TypeScript declarations and license notices. Serve the Wasm file as `application/wasm`.

In a browser module, initialize the engine once and reuse the grading function.

~~~js
import init, { createVerifier } from "./verimath.js";

await init();
const grade = createVerifier({ unit: "deg", requireUnit: true });
console.log(grade("60°", "(pi/3) rad").equivalent); // true
console.log(grade("60°", "pi/3").equivalent);       // null
~~~

`init()` loads the adjacent Wasm file over HTTP. After it resolves, each call runs synchronously in the current browser context. The option types, extraction policies and diagnostic fields match the Node.js API. [Grading rules and result fields](node.md) · [Browser measurements](../benchmarks/browser-grading.md)

## Build and test locally

From a checkout with Rust, Node.js and Python 3.11+ installed, run the commands below. They produce `dist/verimath-checker.html` and the importable files in `dist/browser/`.

~~~sh
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.130
node bindings-node/build.mjs --browser
python -m pip install playwright==1.65.3
python -m playwright install --with-deps --only-shell chromium firefox webkit
python tests/check_browser.py
~~~

The tests operate the HTML file with networking disabled, then check the shared math and completion fixtures in each browser engine by loading the ES module and Wasm from a local HTTP server. [Browser test source](https://github.com/hsreika/VeriMath/blob/main/tests/check_browser.py)
