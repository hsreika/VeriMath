"""Render the two study figures from the checked-in measurements, without plotting dependencies."""

import json
from pathlib import Path

STUDY = Path(__file__).resolve().parent.parent
INK, MUTED, GRID, PURPLE = "#171523", "#514B60", "#D6D0E0", "#6740B3"


def chart(report):
    timing = report["timed_development"]["standard"]
    memory = report["memory"]["metrics"]
    out = [
        """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 690" width="1000" height="690" role="img" aria-labelledby="title desc">
  <title id="title">VeriMath development performance and peak memory</title>
  <desc id="desc">Default grading over 440,433 OpenR1 development responses. Points show median paired improvement and lines show 95% intervals. Separate zero-based bars show peak process working set with prepared answers retained. All values are listed in the accompanying tables.</desc>
  <rect width="1000" height="690" rx="12" fill="#FAF8FC"/>
  <g font-family="system-ui,Segoe UI,sans-serif" style="font-variant-numeric:tabular-nums">"""
    ]

    def text(x, y, label, size=18, fill=INK, anchor="start", weight=400, serif=False):
        family = ' font-family="Georgia,serif"' if serif else ""
        out.append(
            f'    <text x="{x}" y="{y}" font-size="{size}" fill="{fill}" text-anchor="{anchor}" font-weight="{weight}"{family}>{label}</text>'
        )

    def line(x1, y1, x2, y2, color, width=1):
        out.append(
            f'    <path d="M{x1:.2f} {y1} L{x2:.2f} {y2}" fill="none" stroke="{color}" stroke-width="{width}"/>'
        )

    text(38, 48, "OpenR1 development performance", 30, serif=True)
    text(962, 47, "e7a51e9  →  a1ef8eb", 17, MUTED, "end", 600)
    text(38, 82, "25 paired passes  ·  440,433 generations  ·  Default grading", 18, MUTED)
    text(962, 82, "95% intervals", 17, MUTED, "end")
    left, unit = 276, 18
    for tick in range(0, 31, 5):
        x = left + tick * unit
        line(x, 106, x, 301, GRID)
        text(x, 330, f"{tick}%", 16, MUTED, "middle")
    for i, (key, title) in enumerate(
        [
            ("per_s", "Higher throughput"),
            ("p50_us", "Lower median latency"),
            ("p95_us", "Lower p95 latency"),
            ("p99_us", "Lower p99 latency"),
            ("p999_us", "Lower p99.9 latency"),
        ]
    ):
        y = 124 + i * 40
        stats = timing[key]
        sign = 1 if key == "per_s" else -1
        change = stats["paired_pct"] * sign
        lo, hi = sorted(n * sign for n in stats["interval95_pct"])
        text(38, y + 6, title, 18)
        a, b = left + unit * lo, left + unit * hi
        line(a, y, b, y, PURPLE, 3)
        for x in (a, b):
            line(x, y - 7, x, y + 7, PURPLE, 2)
        out.append(f'    <circle cx="{left + unit * change:.2f}" cy="{y}" r="6.5" fill="{PURPLE}"/>')
        text(962, y + 7, f"{change:.1f}%", 21, PURPLE, "end", 600)
    line(38, 356, 962, 356, GRID)
    text(38, 400, "Peak memory with prepared answers", 28, serif=True)
    text(38, 433, "Median process working set in MiB  ·  11 paired runs per workload", 17, MUTED)
    for x, color, label in [(698, MUTED, "Baseline"), (829, PURPLE, "Optimized")]:
        line(x, 427, x + 19, 427, color, 10)
        text(x + 27, 433, label, 16, color, weight=600)
    for i, (key, label) in enumerate(
        [
            ("fraction", "100,000 fractions"),
            ("poly", "20,000 polynomials"),
            ("big", "45,000 large ratios"),
        ]
    ):
        stats = memory[key]["peak_MiB"]
        y = 494 + 61 * i
        text(38, y + 6, label, 18)
        for dy, s, c in [(-10, "baseline", MUTED), (10, "optimized", PURPLE)]:
            value = stats[s]
            line(left, y + dy, left + value * 12.2, y + dy, c, 11)
            text(962, y + dy + 5, f"{value:.2f}", 16, c, "end", 600)
    line(left, 468, left, 638, GRID)
    text(38, 665, "Windows x86-64  ·  Ryzen 7 7840HS  ·  Rust 1.100.1  ·  CPython 3.12.16", 16, MUTED)
    return "\n".join(out + ["  </g>", "</svg>", ""])


if __name__ == "__main__":
    data = json.loads((STUDY / "results.json").read_bytes())
    (STUDY / "performance.svg").write_bytes(chart(data).encode())
