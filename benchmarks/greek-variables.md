# Declaring a Greek variable

On the v0.2 development branch, setting `Verifier(variable="θ")` lets a question compare `(\theta+1)^2` with `θ^2+2θ+1` over the reals. For `λ in [0,2)` compared with `0<λ<2`, the inspection API identifies zero as a counterexample in λ. The default grader still requires a question to declare any variable other than x. [Recorded CLI run](../examples/greek-variables.cast) · [Labelled questions](../examples/greek-variables.jsonl)

The parser accepts the Greek alphabet and common variant letters by exact character identity. Lowercase π denotes the constant. The commands follow the letter names in the Unicode-math table. For example, `\epsilon` is ϵ and `\varepsilon` is ε. Greek μ and the micro sign µ are distinct. The declaration is a single Unicode character. TeX commands are accepted inside operands. A declaration does not add a physical unit, a second indeterminate or a domain for division by a variable. [Pinned Unicode-math table](https://github.com/latex3/unicode-math/blob/50b5278e9e1a8e04be24d0780c89f7070568806d/unicode-math-table.tex) · [Implemented spellings](../src/variable.rs)

## Focused development check

We inspected the first 1,024 questions of development shard 0. Ten answer keys contained a Greek TeX command. Their 20 original generations all received `unsupported_expression` under the dataset's default rubric. The questions illustrate several different roles. Source row 300 requests two triangle angles, row 330 gives a polar equation, and row 372 uses Ω for electrical resistance. None of those three questions can be graded simply by declaring one real variable. This convenience sample provides no population coverage estimate. [Sample locators, statuses and shard digest](greek-variables.json)

The spelling benchmark grades the same 16 polynomial and interval comparisons using Latin x, Unicode θ and TeX `\theta`. Each spelling produced eight correct acceptances and eight correct rejections. On one Windows x86-64 machine, median latency was 6.0, 6.0 and 5.2 µs respectively. The p95 values were 7.1, 7.0 and 7.0 µs. Each run parsed both operands, disabled the reference cache, used one warm-up and timed 20 sweeps. The ten additional CLI fixtures cover undeclared symbols, missing endpoints, exclusion of zero in division, and boxes containing only a factor. The full dataset comparison is reserved for the next mathematical milestone.

Build this checkout in release mode, install `pyarrow==26.0.1`, and use the pinned shard from the full replay. [Benchmark program](greek_variables.py) · [Dataset download](stable.md#openr1-all-questions-and-generations)

~~~sh
python -m verimath check-labels examples/greek-variables.jsonl
python benchmarks/greek_variables.py data/openr1/all/train-00000-of-00020.parquet --output greek-variables.json
~~~
