"""A veRL reward manager for single-turn rollouts that retain the tokenizer's EOS token."""
from verl.experimental.reward_loop.reward_manager.naive import NaiveRewardManager


class EosRewardManager(NaiveRewardManager):
    """Require a generated EOS before accepting the VeriMath callback's verdict."""

    async def run_single(self, data):
        row = data[-1]
        ids = row.batch["responses"]
        if not ids.numel():
            raise ValueError("empty response has no token for a veRL reward")
        mask = row.batch["attention_mask"][-ids.numel():].bool()
        length = int(mask.sum())
        if not length or not mask[:length].all():
            raise ValueError("expected a nonempty, right-padded single-turn response")
        eos = self.tokenizer.eos_token_id
        if not isinstance(eos, int):
            raise ValueError("the tokenizer must define a single EOS token ID")
        ended = int(ids[length - 1]) == eos

        # Let the configured callback validate the rubric and surface operational failures.
        output = await super().run_single(data)
        info = output["reward_extra_info"]
        if "verimath_decided" not in info:
            raise ValueError("EosRewardManager requires a VeriMath reward callback")
        info["verimath_ended"] = ended
        if not ended:
            options = self.config.reward.custom_reward_function.get("reward_kwargs", {})
            fallback = options.get("ungraded_score")
            if fallback is None:
                raise ValueError("ungraded submission: response ended without an EOS token")
            output["reward_score"] = info["score"] = float(fallback)
            info.update(verimath_status="inconclusive", verimath_decided=False)
            if "verimath_reference_index" in info:
                info["verimath_reference_index"] = None
        return output
