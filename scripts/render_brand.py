"""Render the official vectors using Chromium. Requires Playwright and Pillow for this task only."""
import argparse
from io import BytesIO
from pathlib import Path
from urllib.parse import quote

from PIL import Image
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "brand"


def vector(name):
    return "data:image/svg+xml," + quote((BRAND / f"verimath-{name}.svg").read_text(encoding="utf-8"))


def render(output):
    output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw, pw.chromium.launch() as browser:
        page = browser.new_page()
        for name, size in (("compact", 512), ("micro", 64)):
            page.set_viewport_size(dict(width=size, height=size))
            page.set_content(f'<body style="margin:0"><img width="{size}" height="{size}" src="{vector(name)}">')
            page.locator("img").evaluate("(img) => img.decode()")
            data = page.screenshot(omit_background=True)
            (output / f"{name}-{size}.png").write_bytes(data)
            if name == "micro":
                Image.open(BytesIO(data)).save(output / "favicon.ico", sizes=[(16, 16), (32, 32), (48, 48), (64, 64)])
        page.set_viewport_size(dict(width=1280, height=640))
        page.set_content(f'''<style>*{{box-sizing:border-box}}body{{margin:0;background:#171523;color:#f6f3fb;padding:60px 74px;font:24px Georgia,serif}}img{{width:230px}}h1{{font:80px/1.05 Georgia,serif;letter-spacing:-3px;margin:85px 0 25px}}p{{font:29px Arial,sans-serif;color:#d3cfe4}}footer{{border-top:1px solid #666175;margin-top:63px;padding-top:23px;font:20px monospace;color:#ddd9eb}}</style><img alt="VeriMath" src="{vector('wordmark-dark')}"><h1>Mathematics, verified.</h1><p>Exact comparisons for evaluation, training and research.</p><footer>1/2 = 0.5 &nbsp; · &nbsp; Equivalent</footer>''')
        page.locator("img").evaluate("(img) => img.decode()")
        page.screenshot(path=output / "social-preview.png")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    render(parser.parse_args().output)
