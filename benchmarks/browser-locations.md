# Finding a flagged character in the browser

The offline checker on `main` can select the character identified by a grading diagnostic. On 72 original OpenR1 responses, Chromium, Firefox and WebKit each opened the correct input, displayed the correct line and column, and selected the expected range on every case. The RC54 public download and the preceding RC57 checker displayed byte offsets and offered no selection action. [Watch an edit in the checker](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.58/browser-diagnostic.mp4) · [Try the example](../docs/browser.md#find-and-edit-a-flagged-character)

## What was measured

The native RC57 verifier processed all 68,505 responses in three pinned OpenR1 shards with the same grading options as the browser. It returned positions in 19,829 answer keys and 15,095 submissions. We drew 12 positioned records per side per shard by seeded reservoir sampling. The farthest sampled position was byte 43,319 and the largest line number was 1,240. Sampling both sides equally tests navigation in each editor. The population counts come from the full replay. [Input files and hashes](openr1-import.md#all-generations) · [Selected row IDs and raw timings](browser-locations-results.json)

Python independently decoded the UTF-8 prefix ending at each native offset, counted lines and Unicode code points, and measured the selection range in UTF-16 units. The browser checks used the actual form, result text, focused input and textarea selection. The source checker and preceding RC57 checker returned identical native verdicts on all 72 records. One RC54 diagnostic stopped at byte 11 of the key where RC57 stopped at byte 21. Both classified the expression as unsupported.

| Desktop browser on Windows 11 | RC54 grade | Previous RC57 grade | Updated RC57 grade | Go to source |
| --- | ---: | ---: | ---: | ---: |
| Chromium 159.0.8154.6 | 8.9 ms | 9.3 ms | 17.0 ms | 176.5 ms |
| Firefox 159.0 | 16 ms | 16 ms | 25 ms | 274 ms |
| WebKit 27.2 | 263 ms | 265 ms | 271 ms | 314 ms |

Each entry is the median total for **72 actions** across nine sweeps on a Ryzen 7 7840HS laptop. The extra grading time for displaying positions was 6–9 ms per sweep against the preceding RC57 build. The two RC57 checkers contained byte-identical Wasm. One untimed sweep preceded the measurements, and build order rotated each trial. A grading timer covers form submission through the synchronous DOM update. A separate pass times the jump through focus, selection and reading the textarea scroll position. Both exclude input loading, paint and human reading time. These are Playwright desktop browser builds.

## Reproduce

Build the browser checker in this checkout. Build the preceding UI in a second checkout at commit `1190ac812ae047b129a4c78bb6831c9e39cb9759` using the same Rust toolchain and wasm-bindgen version. Download the RC54 checker separately. Install the RC57 Python binding and Playwright 1.65.3 in a CPython 3.12 environment and install the three test browsers. [Browser build commands](../docs/browser.md#build-and-test-locally) · [Public RC54 checker](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.54/verimath-checker.html)

Export all generations from OpenR1 shards 0, 1 and 19, then run the benchmark. It verifies the exports, the public HTML digest and the shared Wasm bytes before timing.

~~~sh
python benchmarks/browser_locations.py shard0.jsonl shard1.jsonl shard19.jsonl --public rc54.html --previous PATH_TO_PREVIOUS_HTML --candidate dist/verimath-checker.html --output locations.json
~~~

For a smaller check without the dataset, run `python tests/check_browser.py` after building. It exercises a mobile-width layout, a pasted multiline answer, a wrapped line, a four-byte character, a missing character at end of input, editing the selected text, and a result without a position.
