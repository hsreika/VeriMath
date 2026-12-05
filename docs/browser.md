# Check a math answer in your browser

Download the v0.1.1 HTML checker and open it directly in your browser. It includes the grader and its licenses. Your inputs stay on the device, and you can use it offline. [Download the HTML checker](https://github.com/hsreika/VeriMath/releases/download/v0.1.1/verimath-checker.html)

Choose **Angle conversion**. With degrees as the reference unit, the checker accepts `(pi/3) rad` for `60°`. Remove `rad` and choose **Check answer**. The verdict becomes **Needs review** because this question requires an explicit unit. Choose **View result JSON** to inspect the reason and diagnostic location. **Different** means the engine established a mismatch.

The stable checker accepts slanted inclusive signs such as ⩽ and ⩾. If a worked answer to a scalar question ends in `2 ⩽ \boxed{3}`, the checker sends it to review because the box marks only one side of the inequality. [Examples and playback](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/slanted-relations.md)

![Offline grading of a fraction, a different choice, conflicting declarations and angle answers with and without a unit](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.51/browser-checker.gif)

## Find and edit a flagged character

The checker shows the line and column in the answer key or submission when the grader identifies a source position. Choose **Go to source** to select the character in its text box. Type a replacement or press Backspace, then choose **Check answer** again. A diagnostic at the end of the text places the caret there so you can finish the expression. The JSON includes the original UTF-8 byte offset. [Watch an extra parenthesis get corrected](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/browser-diagnostic.mp4) · [Checks on original responses](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/browser-locations.md)

For example, use `1/2` as the key, choose **Worked solution**, and paste the two lines below. The extra closing parenthesis is on line 2, column 22.

~~~text
Three berry slices and one peach slice make four out of eight.
Final answer: (3 + 1)) / 8
~~~

## See which endpoint differs

In the v0.1.0 checker, choose **An interval endpoint**. The answer key is `x < 2/3` and the submitted answer is `x <= 2/3`. The result shows that `x = 2/3` satisfies only the submission. Delete the equals sign and choose **Check answer** to see the two sets agree. [Watch the edit](https://github.com/hsreika/VeriMath/releases/download/v0.1.0/browser-counterexample.mp4) · [Build the checker](#build-and-test-locally)

## Use the grader in a web application

Extract the v0.1.1 browser module into a directory your app serves. Keep `verimath.js` and `verimath_bg.wasm` together. The archive also includes TypeScript declarations and license notices. Serve the Wasm file as `application/wasm`. [Download the browser module](https://github.com/hsreika/VeriMath/releases/download/v0.1.1/verimath-browser-0.1.1.zip)

In a browser module, initialize the engine once and reuse the grading function.

~~~js
import init, { createVerifier } from "./verimath.js";

await init();
const grade = createVerifier({ unit: "deg", requireUnit: true });
console.log(grade("60°", "(pi/3) rad").equivalent); // true
console.log(grade("60°", "pi/3").equivalent);       // null
~~~

`init()` loads the adjacent Wasm file over HTTP. After it resolves, each call runs synchronously in the current browser context. The option types, extraction policies and diagnostic fields match the Node.js API. [Grading rules and result fields](node.md) · [Browser measurements](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/browser-grading.md)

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
