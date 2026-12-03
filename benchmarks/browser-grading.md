# Browser grading on GSM8K

Chromium, Firefox and WebKit returned the same ordered verdicts, reasons, diagnostic sides, UTF-8 byte offsets and witnesses as the native Rust CLI on all **5,276** archived GSM8K model responses. Each engine graded 2,001 matches and 3,260 mismatches and abstained on 15 responses. Every decided verdict agreed with the published correctness label. [Pinned GSM8K files](https://github.com/openai/grade-school-math/tree/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data) · [File hashes and individual trials](browser-grading-results.json)

| Runtime on Windows 11 | First offline verdict | Warm grading, answers/s |
| --- | ---: | ---: |
| Chromium 159.0.8154.6 | 20.3 ms | 166,435 |
| Firefox 159.0 | 110 ms | 128,683 |
| WebKit 27.2 | 45 ms | 150,743 |
| CPython 3.12.16 with the native RC43 binding | — | 460,879 |

Values are medians of seven trials on an AMD Ryzen 7 7840HS. For each startup trial, an already-running browser opened the 855,105-byte HTML file in a fresh offline context. Its performance clock measured navigation through the first verdict being written to the page, including decoding the embedded 537,658-byte Wasm module. Browser launch, download and display paint fall outside that interval. WebKit here is a Playwright desktop build on Windows.

For throughput, every runtime reused one single-threaded grading function and the same in-memory answer pairs. The driver checked the full browser results before timing the sweeps, then verified the match count after each sweep. Data transfer, disk I/O and result serialization outside the grading call fall outside the timed loops. These responses use the marked GSM8K numeric format. Symbolic workloads and other hardware have different costs. [Benchmark driver](browser_grading.py)

The recording opens the actual checker offline, switches among equivalent, different and conflicting answers, then removes a required angle unit. [Watch the recording](https://raw.githubusercontent.com/hsreika/VeriMath/af7957141e70c56f194adc786136c43fec1b9bf8/examples/browser-checker.gif) · [Try the checker](../docs/browser.md)

## RC52 build downloads

We repeated the comparison using the HTML checker, browser module, Windows standalone CLI and Python wheel from the same tested commit. The three browser engines agreed with the native CLI on all 5,276 ordered verdicts and diagnostics. From a fresh offline context in an already-running browser, the median first verdict took 20.5 ms in Chromium, 104 ms in Firefox and 41 ms in WebKit. The downloaded HTML file was 870,949 bytes. The input, reporting boundary, seven trials and hardware are the same as above. Pass `--dist` to point the driver at a folder containing the downloaded HTML checker and the extracted `browser/` module. [RC52 timings and verdict digest](rc52-browser-gsm8k.json) · [Tested browser build](https://github.com/hsreika/VeriMath/actions/runs/47013547811) · [Native build](https://github.com/hsreika/VeriMath/actions/runs/47013547841)

## Reproduce

Download the two pinned JSONL files linked above into one directory. Build the browser module and install its test browsers using the browser guide. Install a release-mode native binding from the same checkout in that Python environment, then run the comparison.

~~~sh
python -m pip install .
cargo build --locked --release -p verimath --bin verimath
python benchmarks/browser_grading.py /path/to/gsm8k target/release/verimath --output browser-results.json
~~~

On Windows pass `target/release/verimath.exe`. The driver validates the dataset hashes before grading and stops on the first difference between a browser and the native CLI.
