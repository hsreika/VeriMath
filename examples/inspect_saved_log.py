"""Create a three-answer Inspect log offline for the rescoring tutorial."""
import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from inspect_ai import Task, eval as run_eval
from inspect_ai.dataset import Sample
from inspect_ai.log import read_eval_log, write_eval_log
from inspect_ai.model import ModelOutput, get_model
from inspect_ai.scorer import exact
from inspect_ai.solver import generate


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="path to an Inspect .eval file")
    parser.add_argument("--summary", action="store_true", help="read scores from an existing log")
    args = parser.parse_args()
    if args.summary:
        log = read_eval_log(str(args.output))
        scores = [s for s in log.results.scores if s.scorer == "math_answer"] if log.results else []
        if not scores:
            parser.error("the log has no VeriMath score")
        for result in scores:
            metric = result.metrics.get("accuracy")
            accuracy = f"{metric.value:.1%}" if metric and result.scored_samples else "unavailable"
            print(f"{result.name}: accuracy {accuracy}, {result.scored_samples} scored, "
                  f"{result.unscored_samples} unscored")
        print(f"{sum(s.error is not None for s in log.samples or [])} sample errors")
        return
    if args.output.exists():
        parser.error(f"{args.output} already exists")
    task = Task(name="three-answers", solver=generate(), scorer=exact(), dataset=[
        Sample(id="decimal", input="Write one half as a decimal.", target="1/2"),
        Sample(id="sum", input="What is one plus one?", target="2"),
        Sample(id="domain", input="Give an expression equal to one for every real x.", target="1"),
    ])
    model = get_model("mockllm/model", custom_outputs=[
        ModelOutput.from_content("mockllm/model", answer)
        for answer in [r"Final answer: \boxed{0.5}", "3", "x/x"]])
    with TemporaryDirectory() as logs:
        log, = run_eval(task, model=model, max_samples=1, display="none", log_dir=logs)
        if log.status != "success":
            raise RuntimeError(log.error)
        write_eval_log(log, str(args.output))
    print(f"Saved three fixed responses to {args.output}")


if __name__ == "__main__":
    main()
