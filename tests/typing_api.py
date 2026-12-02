"""Type-check a consumer of the installed wheel with mypy --strict."""
from collections.abc import Iterator
from verimath import MembershipWitness, Prepared, PreparedAnswers, Result, Verifier, verify, verify_iter
from verimath.trl import RewardFunction, make_reward, make_reward_from_columns


def train_score(result: Result) -> float | None:
    return None if result.side == "actual" else -1.0


reference: Prepared = Verifier(variable="t").prepare("1/2")
verdict: Result = reference.verify("0.5")
areas: PreparedAnswers = Verifier(unit="cm²").prepare_any(["22", "94"])
matched_area: tuple[int, Result] = areas.verify("0.0094 m²")
equivalent: bool | None = verify("x/x", "1").equivalent
reward: RewardFunction = make_reward(on_ungraded=train_score, variable="t")
stream: Iterator[Result] = verify_iter((("1", str(i)) for i in range(3)), verifier=Verifier(), batch_size=2)
choice_result: Result = Verifier(choices="ABCD").verify("B", "C")
choice_reward: RewardFunction = make_reward(choices="ABCD")
gsm8k_reward: RewardFunction = make_reward(extraction="gsm8k")
box_rewards: list[float | None] = make_reward(unit="cm²")(["94 cm²"], [["22", "94"]])
formatted_reward: RewardFunction = make_reward(extraction="final_line")
formatted_result: Result = Verifier(extraction="final_line").verify("3", "Final answer: 3")
scores: list[float | None] = reward(
    completions=["0.5", [{"role": "assistant", "content": "2"}]],
    ground_truth=["1/2", "1/2"],
)

coordinate: bool | None = Verifier(answer_type="tuple").verify("(1,2)", "(2,1)").equivalent
set_reward = make_reward(answer_type="set")
ratio_reward = make_reward(answer_type="ratio")
mixed_number_reward = make_reward(answer_type="mixed_number", unit="h", require_unit=True)

numeric_reward: RewardFunction = make_reward(abs_tol="0.01")
numeric_result: Result = Verifier(abs_tol="0.01").verify("3", "3.01")
diagnostic: str = verdict.explain(expected="x", actual="−1+")

duration: Prepared = Verifier(unit="min", require_unit=True).prepare("45")
unit_reward: RewardFunction = make_reward(unit="min", require_unit=True)

mixed_reward: RewardFunction = make_reward_from_columns()
mixed_scores = mixed_reward(["3/4 h", "B"], ["45", "A"], unit=["min", None], choices=[None, "AB"])

comparison: tuple[Result, MembershipWitness | None] = Verifier().inspect("x<2", "x<=2")
if comparison[1] is not None:
    point: str = comparison[1].value
