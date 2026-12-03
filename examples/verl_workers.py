"""Grade padded batches with veRL's real reward loop and two local Ray actors."""
from contextlib import contextmanager
from pathlib import Path
from tempfile import TemporaryDirectory

import ray
from ray.exceptions import RayActorError, RayTaskError
import torch
from transformers import ByT5Tokenizer
from verl.experimental.reward_loop.reward_loop import RewardLoopManager

from verl_cpu_smoke import batch, config


@contextmanager
def local_reward_loop(tokenizer, workers, *overrides):
    """Start a separate CPU-only Ray instance and let each actor load the saved tokenizer."""
    with TemporaryDirectory() as directory:
        tokenizer.save_pretrained(directory)
        settings = config(
            f"reward.num_workers={workers}",
            f'actor_rollout_ref.model.tokenizer_path="{Path(directory).as_posix()}"',
            *overrides,
        )
        ray.init(address="local", num_cpus=2, num_gpus=0, include_dashboard=False,
                 _node_ip_address="127.0.0.1", logging_level="ERROR", log_to_driver=False)
        try:
            loop = RewardLoopManager(settings)
            assert len(loop.reward_loop_worker_handles) == workers
            yield loop
        finally:
            ray.shutdown()


def check_rewards(result, data, scores, statuses):
    rewards = result.batch["rm_scores"]
    expected = torch.zeros_like(data.batch["responses"], dtype=rewards.dtype)
    ends = data.batch["attention_mask"][:, 1:].sum(dim=1) - 1
    expected[torch.arange(len(scores)), ends] = torch.tensor(scores, dtype=rewards.dtype)
    assert torch.equal(rewards, expected)
    details = result.non_tensor_batch
    assert details["score"].tolist() == scores
    assert details["verimath_status"].tolist() == statuses
    assert details["verimath_decided"].tolist() == [
        status in ("equivalent", "not_equivalent") for status in statuses]


def main():
    tokenizer = ByT5Tokenizer(clean_up_tokenization_spaces=False)
    data = batch(tokenizer, [("1/2", r"Therefore \boxed{0.5}."), ("2", "3"), ("1", "x/x")])
    scores = [1.0, 0.0, 0.25]
    statuses = ["equivalent", "not_equivalent", "unsupported_expression"]
    with local_reward_loop(tokenizer, 2, "+reward.custom_reward_function.reward_kwargs.ungraded_score=0.25",
                           "+reward.custom_reward_function.reward_kwargs.include_reference_index=true") as loop:
        check_rewards(loop.compute_rm_score(data), data, scores, statuses)
        print("Two workers returned three ordered terminal rewards:", list(zip(scores, statuses)), flush=True)
        alternate = batch(tokenizer, [("2", "2"), (["22", "94"], "94"), (["1", "2"], "3")])
        result = loop.compute_rm_score(alternate)
        check_rewards(result, alternate, [1., 1., 0.], ["equivalent", "equivalent", "not_equivalent"])
        assert result.non_tensor_batch["verimath_reference_index"].tolist() == [1, 2, 1]
        print("Scalar and alternative keys retained their positions across both workers.", flush=True)
        for key, answer, side in [("1/0", "1", "expected"), ("1", "2^1000000", "actual"),
                                  (["1", "x/x"], "1", "reference 2")]:
            # Put the failing item in the second worker's chunk alongside valid work.
            failed = batch(tokenizer, [("1", "1"), ("2", "2"), (key, answer)])
            try:
                loop.compute_rm_score(failed)
            except RayTaskError as exc:
                assert isinstance(exc, RuntimeError) and side in str(exc.cause), exc
                print("Caller received a grading error:", exc.cause, flush=True)
            else:
                raise AssertionError("A failed worker batch produced a reward tensor")
        check_rewards(loop.compute_rm_score(data), data, scores, statuses)
        print("Both workers graded the next batch after the errors.", flush=True)
        ray.kill(loop.reward_loop_worker_handles[-1], no_restart=True)
        try:
            loop.compute_rm_score(data)
        except RayActorError:
            print("Losing a worker raised a RayActorError at the caller.", flush=True)
        else:
            raise AssertionError("A lost worker produced a reward tensor")

    duration = {"expected": "45", "unit": "min", "require_unit": True}
    mixed = batch(tokenizer, [(duration, "3/4 h"), ({"expected": "B", "choices": "ABC"}, "A"),
                              (duration, "45")])
    with local_reward_loop(tokenizer, 2, "reward.custom_reward_function.name=compute_score_from_rubric") as strict:
        try:
            strict.compute_rm_score(mixed)
        except RayTaskError as exc:
            assert isinstance(exc, ValueError) and "ungraded submission" in str(exc.cause), exc
        else:
            raise AssertionError("The strict policy returned a numeric reward for an ungraded response")
        check_rewards(strict.compute_rm_score(mixed[:2]), mixed[:2], scores[:2], statuses[:2])
        print("The strict policy rejected a missing unit, then graded a duration and a choice on two workers.",
              flush=True)


if __name__ == "__main__":
    main()
