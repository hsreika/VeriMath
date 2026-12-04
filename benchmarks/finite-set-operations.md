# Finite-set expressions

The v0.2 development branch can grade a finite set given as a list, an operation on other finite sets, or a finite list filtered by a real condition. Use the existing `set` answer type. Either side of a comparison may use any supported form. [50 labelled examples](../examples/finite-set-operations.jsonl) · [Terminal recording](../examples/finite-set-operations.cast)

~~~python
from verimath import Verifier

sets = Verifier(answer_type="set")
sets.verify("{1,3}", "({1,2} ∪ {3}) ∖ {2}").equivalent           # True
sets.verify("{2}", "{x in {-1,2} | -1<x<=2}").equivalent        # True
sets.verify("{-1,2}", "{x in {-1,2} | -1<x<=2}").equivalent     # False
sets.verify("{2}", "{x in {0,2} | x/x=1}").equivalent           # None
~~~

## Syntax and limits

Union keeps members present on either side. Intersection requires membership on both sides. Difference keeps members of the left operand absent from the right. Duplicate entries count once after exact normalization, so `{sqrt(8)} ∩ {2sqrt(2)}` is a singleton. Use `∪` or `\cup`, `∩` or `\cap`, and `∖`, `-` or `\setminus`. The TeX difference aliases `\smallsetminus` and `\backslash` also work. Parentheses specify the order when combining different operations or chaining differences. Ungrouped unions or intersections may be repeated.

In `{x in S | condition}`, S must evaluate to a finite set. The bound letter matches the configured variable, which defaults to x. The TeX form `\{x\in S\mid condition\}` has the same meaning. VeriMath solves the condition using its existing real predicate rules and checks membership at each candidate. The exact boundary representation distinguishes an included point from the adjacent open intervals. Candidates for filtering may be rational or a rational offset plus one square-root term. A simple union of lists also accepts other constants supported by the set rubric. [Real predicates and quadratic boundaries](quadratic-boundaries.md)

Free variables in literal members, unbounded builders, implicit universal complements and conditions with unsupported domains go to review. Both operands of an operation and the filter condition on an empty domain still have to be defined. The 64-entry cap counts every listed member before duplicate removal, across the whole expression. Grouping and nested filters share the caller’s depth, work, bit, time and token limits.

For completion grading, “the complement of the set `\boxed{\{1\}}`” supplies an operand. “The union is not the set `\boxed{\{1\}}`” rejects a value. The published v0.1.1 wheel gives credit for both when the expected answer is `{1}`. The development build returns inconclusive. “The intersection of A and B is the set `\boxed{\{1\}}`” still introduces a result.

## Small independent comparison

Four seeded pairs of integer sets produce 24 union, intersection and difference comparisons and eight filtered-set comparisons. Half in each group are equivalent. The wrong submissions pair an expression with a reference containing the extra integer 99. Python set operations and direct integer squaring supply the labels. All engines receive the same TeX strings. The SymPy adapter uses latex2sympy2-extended 1.11.0, evaluates the parsed operation and compares native finite sets. [Driver](finite_set_operations.py) · [Rows, timing summaries and build hashes](finite-set-results.json) · [SymPy set operations](https://docs.sympy.org/latest/modules/sets.html)

| Workload | Engine | Correct | False accepts / rejects | Abstained / errors | Median / p95 µs | Pairs/s | Peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|
| 24 operations | VeriMath v0.1.1 | 0 | 0 / 0 | 24 / 0 | 3.95 / 11.5 | 170,334 | 28.07 |
| | VeriMath development | 24 | 0 / 0 | 0 / 0 | 10.4 / 14.4 | 88,856 | 28.15 |
| | Math-Verify 0.9.0 | 16 | 0 / 8 | 0 / 0 | 14,315.75 / 25,079.4 | 64.6 | 66.62 |
| | SymPy 1.14.0 | 24 | 0 / 0 | 0 / 0 | 16,563.35 / 33,082.9 | 51.3 | 66.00 |
| 8 filters | VeriMath v0.1.1 | 0 | 0 / 0 | 8 / 0 | 2.95 / 4.1 | 303,030 | 28.08 |
| | VeriMath development | 8 | 0 / 0 | 0 / 0 | 11.9 / 13.0 | 82,645 | 28.32 |
| | Math-Verify 0.9.0 | 0 | 0 / 0 | 8 / 0 | 303.75 / 389.6 | 3,223 | 66.96 |
| | SymPy 1.14.0 | 0 | 0 / 0 | 0 / 8 | 11,103.55 / 16,345.0 | 90.5 | 66.47 |

Timing includes parsing both inputs. Each engine ran in its own process on one Windows machine, with one warmup and three timed passes per workload. Throughput uses the median pass. Peak memory is the process high-water mark. Abstention and parser-error timings include the cost of declining the pair. MathHook 0.1.4 raised a parse error on the escaped-brace intersection probe, so it has no timed comparison here. These measurements apply to this corpus and these adapters.

## OpenR1 replay

In the first 4,096 questions on pinned development shard zero, six prompts contained an explicit union, intersection or complement and had a reference written as a braced list of integers. We used all 12 generations. For each question we separately calculated the result and checked both the listed reference and the integer set in each response’s final box. We then graded the complete response twice, first with the original key and then with a mathematically equivalent expression written for this experiment. [Selection, independent solutions and alternate references](finite_set_operations.py) · [Per-response decisions](finite-set-results.json)

| Shard row | Independent solution |
|---:|---|
| 484 | The roots of x² − 3x + 2 are 1 and 2. Both occur in {−2,−1,1,2}. |
| 1783 | The union of {2,5,6} and {3,5} is {2,3,5,6}. |
| 2343 | The common elements of {1,2,5} and {1,3,5} are 1 and 5. |
| 2514 | The strict inequality x/(x−2) < 0 holds on (0,2). Its integer intersection is {1}. This derivation justifies filtering {0,1,2} in the alternate key. |
| 3125 | Removing {0,1} from the stated universe leaves {2,3,4}. Intersecting with {2,3} gives {2,3}. |
| 3157 | The roots of x² − x − 2 are −1 and 2. Only 2 belongs to (−1,2]. |

With the original listed keys, stable and development each accepted 11 responses and left one in review. With the alternate keys, stable abstained on all 12 and development reproduced the original 11 decisions. In the remaining response, the box appears inside the larger statement `A \cap B = \boxed{…}`. The conservative completion extractor keeps that case in review. This exercise measures flexibility in writing keys. Raw dataset coverage on this sample stayed the same.

## Reproduce

Use Python 3.12. Install `verimath==0.1.1` and `psutil==7.2.2` in a separate baseline environment. Run the following from the development checkout. The shard argument adds the natural-response replay. [Pinned shard and download procedure](stable.md#openr1-all-questions-and-generations)

~~~sh
maturin develop --release --locked
cargo test --locked -p verimath --test contract finite_set_operations
python -m verimath check-labels examples/finite-set-operations.jsonl
python -m pip install sympy==1.14.0 math-verify==0.9.0 latex2sympy2-extended==1.11.0 mathhook==0.1.4 psutil==7.2.2 pyarrow==26.0.1
python benchmarks/finite_set_operations.py --baseline-python /path/to/stable/python --shard data/openr1/all/train-00000-of-00020.parquet --output finite-set-results.json
~~~
