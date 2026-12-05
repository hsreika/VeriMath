"""Generate the README banner and warm-batch bar chart. Only the Python standard library is needed."""
import argparse
from dataclasses import dataclass
from decimal import Decimal, ROUND_HALF_UP
from html import escape
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "brand"
OUTPUT = BRAND / "readme"
DATA = ROOT / "benchmarks/v020-comparison.json"
LABELS = {"verimath": "VeriMath", "sympy": "SymPy adapter", "mathhook": "MathHook", "math-verify": "Math-Verify"}


@dataclass(frozen=True)
class Palette:
    paper: str
    ink: str
    secondary: str
    rule: str
    accent: str


THEMES = {
    "light": Palette("#FAF8FC", "#171523", "#514B60", "#C4BCD2", "#6740B3"),
    "dark": Palette("#171523", "#F6F3FB", "#D2CADF", "#5D546C", "#BDA4FF"),
}


def banner(theme, colors):
    # Embed the master's own viewBox, paths and gradient IDs in the standalone SVG.
    master = (BRAND / f"verimath-wordmark-{theme}.svg").read_text(encoding="utf-8")
    master = master[master.index("<svg "):].strip()
    master = master.replace("<svg ", '<svg x="34" y="17" width="314" height="85.15" ', 1)
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 840 206" role="img" aria-labelledby="title desc">
  <title id="title">VeriMath — Mathematics, verified.</title>
  <desc id="desc">One half and 0.5 mark the same point between zero and one.</desc>
  <rect width="840" height="206" fill="{colors.paper}"/>
  {master}
  <text x="43" y="155" fill="{colors.ink}" font-family="Georgia,serif" font-size="45">Mathematics, <tspan font-style="italic">verified.</tspan></text>
  <path d="M565 100H777 M565 92v16 M777 92v16 M618 96v8 M724 96v8" fill="none" stroke="{colors.rule}" stroke-width="2"/>
  <path d="M671 75v50" stroke="{colors.accent}" stroke-width="2"/>
  <circle cx="671" cy="100" r="6" fill="{colors.ink}"/>
  <g fill="{colors.secondary}" text-anchor="middle" font-family="Georgia,serif">
    <text x="671" y="64" font-size="31">½</text><text x="671" y="155" font-size="29">0.5</text>
    <text x="565" y="138" font-size="23">0</text><text x="777" y="138" font-size="23">1</text>
  </g>
</svg>
'''


def batches():
    data = json.loads(DATA.read_bytes(), parse_float=Decimal)
    timings = {k: run["serial_common_batch"] for k, run in data["runs"].items() if run.get("serial_common_batch")}
    if timings.keys() != LABELS.keys():
        raise ValueError("The chart must account for every measured serial common batch.")
    rows = []
    for key, batch in timings.items():
        if batch["pairs"] != 128 or batch["n"] != 9:
            raise ValueError(f"Unexpected sample for {key}")
        milliseconds = batch["median_us"] / Decimal(1000)
        if not 0 <= milliseconds <= 100:
            raise ValueError(f"Median for {key} is outside the labelled axis.")
        label = f"VeriMath v{data['packages'][key]}" if key == "verimath" else LABELS[key]
        rows.append((milliseconds, key, label))
    return sorted(rows)


def chart(colors, rows):
    start, end = 178, 462
    descriptions, bars = [], []
    for row, (milliseconds, key, label) in enumerate(rows):
        y = 99 + 40 * row
        width = milliseconds * (end - start) / 100
        value = milliseconds.quantize(Decimal("0.001"), rounding=ROUND_HALF_UP)
        ink = colors.accent if key == "verimath" else colors.ink
        fill = colors.accent if key == "verimath" else colors.secondary
        label_y = y + 6
        if key == "verimath":
            label_y = y - 2
            bars.append(f'    <text x="16" y="{y + 17}" fill="{ink}" font-size="16">release candidate</text>')
            label_description = f"{label} release candidate"
        else:
            label_description = label
        descriptions.append(f"{label_description} {value} milliseconds")
        bars.append(f'''    <text x="16" y="{label_y}" fill="{ink}" font-size="19">{label}</text>
    <rect x="{start}" y="{y - 6}" width="{width:.6f}" height="12" fill="{fill}"/>
    <text x="{start + width + 8:.3f}" y="{y + 6}" fill="{ink}" font-size="20" stroke="{colors.paper}" stroke-width="4" paint-order="stroke">{value}</text>''')
    guides = []
    ticks = []
    for ms in (0, 25, 50, 75, 100):
        x = start + ms * (end - start) / 100
        if ms:
            guides.append(f'    <path d="M{x:g} 80V238" stroke="{colors.rule}" stroke-dasharray="2 4"/>')
        ticks.append(f'<path d="M{x:g} 238v5" stroke="{colors.secondary}"/><text x="{x:g}" y="262" text-anchor="middle">{ms}</text>')
    return f'''<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 540 278" role="img" aria-labelledby="title desc">
  <title id="title">Median time for 128 warm scalar comparisons</title>
  <desc id="desc">{escape(", ".join(descriptions))}. Bar lengths use a linear scale from 0 to 100 milliseconds.</desc>
  <rect width="540" height="278" fill="{colors.paper}"/>
  <g font-family="system-ui,Segoe UI,sans-serif">
    <text x="16" y="36" fill="{colors.ink}" font-family="Georgia,serif" font-size="25">Warm scalar comparisons</text>
    <text x="523" y="36" text-anchor="end" fill="{colors.secondary}" font-size="17">median, ms</text>
    <text x="16" y="61" fill="{colors.secondary}" font-size="17">128 comparisons per batch · one Windows host</text>
{chr(10).join(guides)}
{chr(10).join(bars)}
    <path d="M{start} 238H{end}" stroke="{colors.rule}"/>
    <g fill="{colors.secondary}" font-size="16">
      {chr(10).join(ticks)}
    </g>
  </g>
</svg>
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="compare committed SVGs with generated bytes")
    args = parser.parse_args()
    rows = batches()
    if not args.check:
        OUTPUT.mkdir(exist_ok=True)
    for theme, colors in THEMES.items():
        for name, svg in (("banner", banner(theme, colors)), ("scalar-batch", chart(colors, rows))):
            path = OUTPUT / f"{name}-{theme}.svg"
            if args.check:
                if path.read_text(encoding="utf-8") != svg:
                    raise SystemExit(f"Regenerate {path.relative_to(ROOT)}")
            else:
                path.write_bytes(svg.encode("utf-8"))


if __name__ == "__main__":
    main()
