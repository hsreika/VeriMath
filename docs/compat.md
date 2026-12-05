# Migrate a Math-Verify reward function

The stable Python package includes `verimath.compat`. Use it where a pipeline still has the original reference and model response. Math-Verify 0.9.0 parses text into a list of symbolic expressions and fallback strings, then compares candidates. VeriMath grades the original pair under one bounded policy and retains source locations. [Upstream parser](https://github.com/huggingface/Math-Verify/blob/ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b/src/math_verify/parser.py) · [Upstream comparison](https://github.com/huggingface/Math-Verify/blob/ba3d3aaff23b3f4cac7a14672b4f6e293d97c98b/src/math_verify/grader.py)

~~~python
from verimath import compat

assert compat.verify(r"\boxed{1/2}", r"Working. \boxed{0.5}")
result = compat.compare("1", "x/x")
assert result.equivalent is None
print(result.status, result.side)
~~~

`compare(gold, target)` returns the native result. `verify(gold, target)` returns a Boolean on a decided comparison and raises `UndecidedError` on every other outcome. The exception carries the original `result`. Two identical unsupported strings can therefore go to review. Pass strings directly and remove upstream `parse` calls. Existing SymPy expressions, lists of parsed alternatives, upstream extraction configurations, rounding, numeric precision, set-relation coercion, per-call timeout options and symbolic fallbacks are outside this adapter. Unsupported keyword arguments raise `TypeError`. Use `Verifier` for explicit tolerances, alternative keys and resource budgets.

### Training and evaluation

For OpenR1's `solution` column, pass `compat.accuracy_reward` as a TRL reward function. It accepts plain text or a final assistant message and returns `1.0`, `0.0` or `None` per row. Unsupported keys and submissions are skipped. Operational failures raise with the native status. For TRL datasets with `ground_truth`, use `verimath.trl.make_reward`. For veRL's scalar contract use the existing `compute_score` callback and choose an explicit ungraded policy. Check `verimath_decided` when aggregating. [OpenR1 callback](https://github.com/huggingface/open-r1/blob/5b6ff22b3fb7aa069c54866e517f39dfc3160e09/src/open_r1/rewards.py) · [TRL accuracy reward](https://github.com/huggingface/trl/blob/7059eff8bf2ca8d4be515e9ba1fa7190a0c5438e/trl/rewards/accuracy_rewards.py) · [veRL callback](https://github.com/verl-project/verl/blob/6cfea91057b6b62d84c275b2cce412252e5b13b5/verl/experimental/reward_loop/reward_score/math_verify.py) · [veRL example](verl.md)

The adapter uses the Rust engine exclusively. An independent backend can disagree about domains, choose a different expression from a completion, or return a Boolean for unsupported input. A second backend needs its own limits and disagreement audit before its decisions can be used for training rewards. [Differential results](https://github.com/hsreika/VeriMath/blob/43603f8f095f6f89624083c78cb4a98267036953/benchmarks/stable.md)

To exercise the migration in a real CPU training step, run `python examples/trl_cpu_smoke.py --openr1` in the TRL test environment. The trainer reads the `solution` column, receives three controlled rollouts and updates a small model. The recorded group advantages were +0.5 for the match, −0.5 for the mismatch and 0 for the ungraded response. The script checks that the model weights changed and stayed finite. [Training example](../examples/trl_cpu_smoke.py) · [Environment setup](../CONTRIBUTING.md)
