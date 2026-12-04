# Execution and limits

The root crate contains the public Rust API and the JSON CLI. The binding crate maps Python strings, results and exceptions at the language boundary. The mathematical implementation is shared.

1. Check the operand byte length and charge the scan. Select the expression slice and tokenize it with byte offsets into the original input.
2. A bounded recursive-descent parser evaluates rational polynomials directly into a dense vector of reduced coefficients. Square-root constants use a sparse map from square-free integers to rational coefficients. Products pull the greatest common divisor of two keys outside the root before multiplying the remaining factors. Immediate evaluation avoids constructing and traversing a second syntax tree. Powers use squaring and multiplication uses bounded convolution.
3. Each comparison contributes changes in the number of failed conditions at rational roots. An affine difference contributes at most one root. A supported quadratic difference contributes at most two. The quadratic path charges work for the bit lengths of the discriminant numerator and denominator before computing their integer square roots. It verifies both squares exactly. A double root changes membership only at the point. An absolute-value comparison needs at most three roots. The parser holds two adjacent operands and a sorted map of changes. A final pass retains the boundaries where membership changes or an isolated point differs from both neighbors. This covers bounded intervals, rays, isolated points and their unions.
4. Compare canonical values. Different constant coefficients give an inexpensive certificate at zero in the declared variable. Inspection can also produce an exact counterexample for unequal real solution sets. It merges their sorted boundary lists and compares membership on each boundary and each adjacent open cell. In a bounded open cell, the mediant of the two rational endpoints lies strictly inside. An unbounded cell admits zero or an integer beyond its finite endpoint. The scan consumes the remaining work and time budget and checks the rational size limit. [Examples and measurements](../benchmarks/membership-witness.md)

RC7 also builds the same real solution-set representation from explicit intervals. A union of n intervals contributes at most 2n finite endpoints to the sorted map. For unions the sweep tracks positive coverage. For chains it tracks the number of failed comparisons and includes locations where that count is zero. Token, input, work and coefficient limits apply along both paths.

| Limit | Default | Implementation ceiling or unit |
| --- | ---: | --- |
| Input bytes per operand | 65,536 | 1,048,576 UTF-8 bytes, including prose |
| Syntax depth | 24 | 32 nested groups, fraction levels or unary signs |
| Syntax tokens | 2,048 | 8,192, bounds parsed nodes and chain length |
| Numerator or denominator bits | 1,024 | 4,096 per reduced coefficient |
| Polynomial degree | 32 | 128, at most 129 stored coefficients |
| Work per operand | 100,000 | Input bytes, tokens, normalized terms and arithmetic steps consume units |
| Time per operand | 250 ms | Cooperative elapsed time |
| Reference cache | 32 | Up to 64 successful strict parses, FIFO, 0 disables |
| Batch workers | Up to 4 | 1–16 per verifier, initialized on first parallel batch |
| Batch size | 4,096 pairs | Also 8 MiB of input per call |

Operand, coefficient, boundary and conversion storage are bounded. For a chain of m comparisons, at most 3m rational roots enter the map, each subject to the coefficient bit limit. The sweep uses O(m log m) rational comparisons and O(m) storage. Decimal conversion checks significant digits and decimal places before allocating large integers. Multiplication checks degree before allocating the product. Intermediate integer operations and GCD reductions can temporarily exceed the stored bit limit. Work units do not represent CPU cycles. The Rust cancellation flag and deadline are polled at cooperative checkpoints. Neither can interrupt an individual bigint operation, a lock acquisition or OS scheduling.

A verifier admits one batch at a time. Overlapping batches on the same verifier receive a batch-level resource result. Independent scalar calls and prepared comparisons can run concurrently. Rayon preserves input order. Each pair receives its own budgets. A shared immutable prepared value survives cache eviction. Cache access is locked only for lookup and insertion. The caller controls the lifetime and count of verifier and prepared objects.

Python detaches the interpreter around native grading. Batch conversion holds strong string references until all native workers rejoin. Python owns the original Unicode data and may cache a UTF-8 representation. The binding bounds pair count and preflights character counts before batch conversion. Each batch snapshots up to 4,097 list items in one Python list operation. The extra item detects a batch over the 4,096-pair limit. Immutable string references in the snapshot remain valid during detached grading if the caller mutates the original list. RC33 can import with the GIL disabled on free-threaded CPython 3.14 and 3.15. [Wheel selection and measurements](../benchmarks/free-threaded.md)

The engine performs no evaluation of Python source, subprocess launch, network access or external CAS call. A caller that needs hard time or memory isolation can put a verifier in a supervised process. The CLI accepts a single pair or a JSON Lines stream. The default JSONL path grades one row at a time and flushes each result. With multiple workers, a private Rayon pool decodes and grades contiguous groups of complete records from a bounded read buffer. A single writer merges groups in input order, computes review counts and flushes each result. Records that span buffers use the same bounded physical-line reader as the default path. Each grading lane, including the serial fallback, retains at most eight verifier configurations in a FIFO cache. [CLI contract](cli.md)
