# Grading AQuA rationales from an installed Node package

Node RC44 and the native Python binding returned the same status, nullable decision, message, side, UTF-8 offset and witness on all 97,975 AQuA rationales. Each grader used the source answer key, the allowed choices A–E and completion extraction. The results included 66,960 matches, nine mismatches and 31,006 abstentions. Some published keys are wrong. The earlier review checks the underlying math for the nine disagreements. [Published dataset](https://huggingface.co/datasets/deepmind/aqua_rat/tree/33301c6a050c96af81f63cad5562cb5363e88971/raw) · [Independent review](choice-records.md) · [Hashes, counts and timings](node-rubrics-results.json)

| Warm single-worker grading, Windows x64 | Median for 97,975 rationales |
| --- | ---: |
| Node.js 24.22.3 with the RC44 WebAssembly package | 377 ms |
| CPython 3.12.16 with the RC43 native extension | 151 ms |

The benchmark creates one verifier per runtime. It first grades all three splits and hashes every verdict field in input order. Seven subsequent passes time the synchronous call and reading its decision. File loading, installation, process startup and hashing are outside those timings. The Node run loaded the module installed from the packed npm tarball; the Python run loaded the native wheel. [Reproduction harness](node_rubrics.py) · [Node worker](node_rubrics.mjs)

### Malformed text

The previous Node build awarded credit for a response containing an isolated UTF-16 surrogate before a correct final answer. RC44 now reports a parse failure on the submission, in agreement with Python. The replay compared 44 controls covering isolated high and low surrogates, valid emoji, a literal replacement character, invalid answer keys, and input-length boundaries. The TypeScript consumer also checks that a missing unit abstains under an explicit-unit rule. [Terminal recording](../examples/node-rubrics.cast) · [Node guide](../docs/node.md)

### Reproduce

Download the test, validation and train Parquet files from the pinned dataset above. Build the Node module, pack it with npm, and install the tarball in a clean project. With the native VeriMath wheel and PyArrow in the Python environment, run the following command. The harness checks the original Parquet digests before grading. [Build instructions](../docs/node.md#build-from-source)

~~~sh
python benchmarks/node_rubrics.py test.parquet validation.parquet train.parquet --module /path/to/project/node_modules/verimath-node
~~~
