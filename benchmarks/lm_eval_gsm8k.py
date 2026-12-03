"""Replay recorded GSM8K responses through the lm-eval task and its stock filters."""
import argparse
from collections import Counter
from importlib.metadata import version
import json
import logging
from pathlib import Path
import platform
import re
from time import perf_counter

from datasets import Dataset, DatasetDict
from lm_eval.api.model import LM
from lm_eval.evaluator import evaluate
from lm_eval.tasks import TaskManager
from lm_eval.tasks._yaml_loader import load_yaml
import lm_eval.tasks

from gsm8k import CONTROL, FILES, MODELS, REV, load_data

TASK = "verimath_gsm8k"
EXAMPLE = Path(__file__).resolve().parents[1] / "examples" / "lm_eval_gsm8k"
STOCK = Path(lm_eval.tasks.__file__).parent / "gsm8k" / "gsm8k.yaml"


class Replay(LM):
    def __init__(self, responses):
        super().__init__()
        self.responses = responses

    def generate_until(self, requests):
        return [self.responses[req.doc_id] for req in requests]

    def loglikelihood(self, requests):
        raise NotImplementedError

    def loglikelihood_rolling(self, requests):
        raise NotImplementedError


def run(manager, config, docs, responses):
    # Only the local data source and number of demonstrations change for replay.
    dataset = DatasetDict(test=Dataset.from_list(docs))
    tasks = manager.load({**config, "custom_dataset": lambda **_: dataset,
                          "training_split": None, "fewshot_split": None, "num_fewshot": 0})
    start = perf_counter()
    report = evaluate(Replay(responses), tasks, bootstrap_iters=0, log_samples=True)
    seconds = perf_counter() - start
    name = config["task"]
    outcomes = {}
    samples = report["samples"][name]
    metrics = report["results"][name]
    for sample in samples:
        index = sample["doc_id"]
        assert sample["resps"] == [[responses[index]]]
        key = sample["filter"]
        if key == "raw":
            match, different, ungraded = (sample[m] for m in
                                         ("answer_match", "answer_mismatch", "answer_ungraded"))
            assert match + different + ungraded == 1
            value = None if ungraded else bool(match)
        else:
            value = bool(sample["exact_match"])
        result = outcomes.setdefault(key, {})
        assert index not in result
        result[index] = value
    ordered = {key: [by_id[i] for i in range(len(docs))] for key, by_id in outcomes.items()}
    for key, values in ordered.items():
        if key == "raw":
            for metric, value in (("answer_match", True), ("answer_mismatch", False), ("answer_ungraded", None)):
                assert metrics[f"{metric},{key}"] == values.count(value) / len(values)
        else:
            assert metrics[f"exact_match,{key}"] == values.count(True) / len(values)
    return ordered, round(seconds, 3)


def summarize(values, labels):
    counts = Counter()
    for result, label in zip(values, labels, strict=True):
        if result is None:
            counts["ungraded"] += 1
        elif result:
            counts["true_credit" if label else "false_credit"] += 1
        else:
            counts["false_rejection" if label else "true_rejection"] += 1
    return {key: counts[key] for key in ("true_credit", "true_rejection", "false_credit", "false_rejection", "ungraded")}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("data", nargs="?", type=Path, help="directory with the two GSM8K archive files")
    parser.add_argument("--output", type=Path, help="save detailed counts and elapsed replay times")
    args = parser.parse_args()
    if args.output and not args.data:
        parser.error("--output requires an archive directory")
    logging.getLogger("lm_eval").setLevel(logging.ERROR)
    manager = TaskManager(include_path=str(EXAMPLE), include_defaults=False)
    assert TASK in manager.all_tasks
    custom = load_yaml(EXAMPLE / f"{TASK}.yaml")
    stock = load_yaml(STOCK)
    control_docs = [{"question": f"Control {i}", "answer": ref} for i, (ref, _, _) in enumerate(CONTROL)]
    responses = [response for _, response, _ in CONTROL]
    controls, _ = run(manager, custom, control_docs, responses)
    assert controls["raw"] == [truth for _, _, truth in CONTROL]
    control_stock, _ = run(manager, stock, control_docs, responses)
    print(f"{len(CONTROL)} marked-answer controls passed through {TASK}", flush=True)
    errors = [
        ("bad key", "A: 2", ValueError, "reference"),
        ("#### 2", "A: " + "9" * 100_000, RuntimeError, "resource_limit_exceeded"),
    ]
    for ref, response, error_type, expected_message in errors:
        try:
            custom["process_results"]({"answer": ref}, [response])
        except error_type as error:
            assert expected_message in str(error), error
        else:
            raise AssertionError("Expected the grading error to propagate")
    if not args.data:
        return
    rows = load_data(args.data)
    questions = [json.loads(line)["question"] for line in (args.data / "test.jsonl").read_bytes().splitlines()]
    docs = [{"question": questions[i // len(MODELS)], "answer": row[0]} for i, row in enumerate(rows)]
    responses = [row[1] for row in rows]
    labels = [row[2] for row in rows]
    expected = [row[3] for row in rows]
    detail = dict(archive_revision=REV, input_sha256=FILES, questions=len(questions), responses=len(rows),
                  python=platform.python_version(), platform=platform.platform(),
                  packages={k: version(k) for k in ("lm_eval", "verimath", "datasets")},
                  controls={"reference": [c[2] for c in CONTROL], **controls, **control_stock},
                  runs={})
    normalized = [re.sub(r"(?m)^A: ", "#### ", value) for value in responses]
    print(f"{'Rule / filter':39} {'Credit':>6} {'Wrong':>6} {'Review':>6} {'False credit':>12} {'False rejection':>15}", flush=True)
    for label, config, text in (("verimath", custom, responses), ("stock", stock, responses),
                                ("stock_marker_normalized", stock, normalized)):
        outcomes, seconds = run(manager, config, docs, text)
        if label == "verimath":
            assert outcomes["raw"] == expected
        filters = {}
        for key, values in outcomes.items():
            counts = summarize(values, labels)
            filters[key] = {"counts": counts, "by_model": {
                model: summarize(values[i::len(MODELS)], labels[i::len(MODELS)]) for i, model in enumerate(MODELS)}}
            rule = f"{label}/{key}"
            print(f"{rule:39} {values.count(True):6} {values.count(False):6} {counts['ungraded']:6} "
                  f"{counts['false_credit']:12} {counts['false_rejection']:15}", flush=True)
        detail["runs"][label] = {"replay_seconds": seconds, "filters": filters}
    if args.output:
        args.output.write_text(json.dumps(detail, indent=2) + "\n", encoding="utf8")


if __name__ == "__main__":
    main()
