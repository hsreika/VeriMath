"""Coverage on the first generation of the first 24 OpenR1 default/train rows."""
import collections
import hashlib
import json
import statistics
from importlib.metadata import version
from pathlib import Path
from time import perf_counter_ns
from urllib.parse import urlencode
from urllib.request import urlopen
from verimath import Verifier

REVISION = "e4e141ec9dea9f8326f4d347be56105859b2bd68"
DATASET = "open-r1/OpenR1-Math-220k"


def fetch(offset, length=4):
    params = dict(dataset=DATASET, config="default", split="train", length=length, offset=offset)
    with urlopen("https://datasets-server.huggingface.co/rows?" + urlencode(params), timeout=20) as response:
        if response.headers.get("x-revision") != REVISION:
            raise RuntimeError("dataset revision changed; use the recorded revision before comparing runs")
        return json.load(response)["rows"]


def main():
    verifier = Verifier(completion=True)
    rows = []
    for offset in range(0, 24, 4):
        for item in fetch(offset):
            if set(item["truncated_cells"]).intersection({"answer","generations"}):
                raise ValueError("truncated dataset-server response")
            row = item["row"]
            expected, actual = row["answer"], row["generations"][0]
            result = verifier.verify(expected, actual)
            samples = []
            for _ in range(9):
                start = perf_counter_ns()
                verifier.verify(expected, actual)
                samples.append(perf_counter_ns()-start)
            digest = hashlib.sha256(json.dumps([expected, actual], ensure_ascii=False).encode()).hexdigest()
            rows.append(dict(index=item["row_idx"], uuid=row["uuid"], sha256=digest,
                             bytes=len(actual.encode()), status=result.status, side=result.side,
                             median_warm_us=statistics.median(samples)/1000))
    report = dict(verimath=version("verimath"), dataset=DATASET, revision=REVISION, split="default/train",
                  counts=collections.Counter(r["status"] for r in rows), rows=rows)
    Path(__file__).with_name("openr1-results.json").write_text(json.dumps(report,indent=2)+"\n", encoding="utf-8")
    print(report["counts"])


if __name__ == "__main__":
    main()
