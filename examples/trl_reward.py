"""Run with python -m examples.trl_reward, or pass make_reward() to a trainer."""
from verimath.trl import default_ungraded, make_reward

__all__ = ["default_ungraded", "make_reward"]

if __name__ == "__main__":
    reward = make_reward()
    print(reward(completions=["0.5", "2", "x/x"], ground_truth=["1/2"] * 3))
