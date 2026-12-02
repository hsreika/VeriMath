# Free-threaded CPython

RC33 can load its Rust extension while the Python global interpreter lock (GIL) stays disabled. RC32’s regular wheel was rejected by free-threaded CPython 3.14.10 on Windows. A version-specific source build of RC32 installed, but importing it emitted a runtime warning and enabled the GIL for the process.

## Installing the wheel

Run the command below with the interpreter that will grade the answers. Pip selects the compatible RC33 wheel for your platform. [Public release and checksums](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.33)

| Interpreter | RC33 wheel tag |
| --- | --- |
| Regular CPython 3.10 through 3.14 | `cp310-abi3` |
| Free-threaded CPython 3.14 | `cp314-cp314t` |
| Regular or free-threaded CPython 3.15 | `cp315-abi3.abi3t` |

~~~sh
python -m pip install --no-index -f https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33 verimath==0.1.0rc33
python -c "import sys; print(sys._is_gil_enabled()); import verimath; print(sys._is_gil_enabled())"
~~~

On a free-threaded interpreter in its default configuration, both lines print `False`. The Python runtime decides whether the GIL is enabled. VeriMath leaves that choice intact. Regular CPython 3.15 can also use the existing `cp310-abi3` wheel. [CPython extension guidance](https://docs.python.org/3/howto/free-threading-extensions.html) · [Maturin wheel selection](https://www.maturin.rs/bindings.html)

## Concurrent use

Scalar verification, prepared keys and the reference cache can be shared across Python threads. A batch takes a bounded snapshot of the submitted list before extracting the strings. A caller replacing the rows while grading gets results for one consistent snapshot. One verifier continues to admit one native batch at a time. Use an independent verifier for each overlapping batch or use one batch with multiple native workers. Advance each streaming iterator from a single consumer. [Concurrency and limits](../docs/architecture.md) · [Regression tests](../tests/test_threading.py)

## Timings for 5,276 model responses

| Installed wheel and interpreter | One scalar caller, ms | Four scalar callers, ms | Iterator with four native workers, ms |
| --- | ---: | ---: | ---: |
| RC32, regular | 20.372 | 6.372 | 10.527 |
| RC33, regular | 17.192 | 7.282 | 11.224 |
| RC33, free-threaded | 15.684 | 4.987 | 11.394 |

Four Python callers sharing one verifier took 4.987 ms with the GIL disabled and 7.282 ms with it enabled on RC33. Both configurations beat the single caller here. Native grading releases the GIL in both builds. The four callers each processed one contiguous quarter of the file, sharing a 32-entry reference cache. The iterator submitted native batches of 128. Its medians were close across the two RC33 builds. These are measurements of complete interpreter and scheduling configurations on one machine.

We ran the installed wheels on Windows 11 x64 with an AMD Ryzen 7 7840HS, CPython 3.15.2, maturin 1.16.0 and Rust 1.100.1 release builds. Each cell is a separate process with one warm-up and eleven timed sweeps over the same in-memory archived GSM8K responses. The driver checks the SHA-256 of the source archive and all 5,276 ordered diagnostic records against the RC32 scalar reference. Timing includes Python dispatch, reference-cache lookup, grading and collecting Python result objects. File decoding, process startup, initial worker creation and digest checks run outside the timer. The p95 is the slowest of the eleven sweeps. [Raw samples and tail times](free-threaded-results.json) · [GSM8K corpus and labels](gsm8k.md) · [Terminal transcript](../examples/free-threaded.cast) · [Watch the recording](https://github.com/hsreika/VeriMath/releases/download/v0.1.0-rc.33/verimath-rc33-free-threaded.mp4)

Use identical CPython patch versions for all three benchmark environments. Install the RC32 wheel into the first regular environment and the RC33 wheel into the other two. Download the [pinned model archive](https://raw.githubusercontent.com/openai/grade-school-math/3101c7d5072418e28b9008a6636bde82a006892c/grade_school_math/data/example_model_solutions.jsonl), then run the [driver](free_threaded.py).

~~~sh
python benchmarks/free_threaded.py example_model_solutions.jsonl --baseline-python path/to/rc32/python --standard-python path/to/rc33/python --threaded-python path/to/rc33t/python --output results.json
~~~
