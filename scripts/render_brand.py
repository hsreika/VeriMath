"""Render the official vectors using Chromium. Requires Playwright and Pillow for this task only."""
import argparse
from io import BytesIO
from pathlib import Path
from urllib.parse import quote

from PIL import Image
from PIL.PngImagePlugin import PngInfo
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
BRAND = ROOT / "brand"


def vector(name):
    return "data:image/svg+xml," + quote((BRAND / f"verimath-{name}.svg").read_text(encoding="utf-8"))


def render_social_preview(page, output):
    page.set_viewport_size(dict(width=1280, height=640))
    page.goto((BRAND / "social-preview.svg").as_uri())
    page.evaluate("""async () => {
        for (const name of ["Georgia", "Georgia Italic", "Arial"]) {
            try {
                await new FontFace("preview-check", 'local("' + name + '")').load();
            } catch {
                throw new Error("Install the required social preview font: " + name);
            }
        }
        const wordmark = new Image();
        wordmark.src = document.querySelector("image").getAttribute("href");
        await wordmark.decode();
        await document.fonts.ready;
    }""")
    metadata = PngInfo()
    metadata.add(b"sRGB", bytes([0]))  # PNG standard RGB, perceptual rendering intent.
    with Image.open(BytesIO(page.screenshot())) as raster:
        raster.convert("RGB").save(output / "social-preview.png", pnginfo=metadata, optimize=True)


def render(output):
    output.mkdir(parents=True, exist_ok=True)
    with sync_playwright() as pw, pw.chromium.launch(args=["--force-color-profile=srgb", "--disable-lcd-text"]) as browser:
        page = browser.new_page(device_scale_factor=1)
        for name, size in (("compact", 512), ("micro", 64)):
            page.set_viewport_size(dict(width=size, height=size))
            page.set_content(f'<body style="margin:0"><img width="{size}" height="{size}" src="{vector(name)}">')
            page.locator("img").evaluate("(img) => img.decode()")
            data = page.screenshot(omit_background=True)
            (output / f"{name}-{size}.png").write_bytes(data)
            if name == "micro":
                Image.open(BytesIO(data)).save(output / "favicon.ico", sizes=[(16, 16), (32, 32), (48, 48), (64, 64)])
        render_social_preview(page, output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    render(parser.parse_args().output)
