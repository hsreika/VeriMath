# Official VeriMath visual identity

Use the [original vectors](https://github.com/hsreika/VeriMath/tree/064c1aa88431ff47ac4a3c8897404c00d346fe49/brand) at their intrinsic aspect ratios. The nine supplied masters are the source for all raster derivatives.

| Surface | Asset | Treatment |
| --- | --- | --- |
| README, site navigation, footer and checker | `verimath-wordmark-light.svg` on pale backgrounds, `verimath-wordmark-dark.svg` on dark backgrounds | The letterforms are already drawn in the SVG. Use meaningful alternative text once per link. |
| Large release presentation | `verimath-primary.svg` | Keep the integrated letterforms visible. Prefer a width of at least 144 px. |
| App icons | `verimath-compact.svg` | Use a square canvas, at least 32 px. |
| Favicons | `verimath-micro.svg` | Simplified official artwork for 16–32 px rendering. |
| Single-ink applications | Primary or compact black on light, white on dark | Select the supplied monochrome version. |

Keep at least one quarter of the mark’s displayed height clear of neighboring elements. Keep a wordmark at least 104 px wide. These are usage recommendations from the light/dark rendering review. Scale uniformly and preserve the included transparent margins.

## Color and typography

The wordmark uses ink `#171523` or `#F6F3FB`. The compact artwork includes cyan `#4DBFEA`, blue `#379CE5`, indigo `#596DE1` and violet `#7549D6`, with its original gradient stops intact. The site uses Georgia for editorial headings, system sans-serif for control labels and system monospace for mathematical inputs. Interface text uses separate high-contrast colors.

## Release and social assets

The [1280 × 640 preview](../website/social-preview.png) uses the official dark wordmark. A repository administrator can upload it under **Settings → General → Social preview → Edit**. GitHub shows the owner’s avatar separately. The preview upload does not require changing the owner’s identity.

To regenerate at the repository root, install Playwright and Pillow in a separate tools environment, install Chromium, and run `python scripts/render_brand.py <output-directory>`. Keep the favicon and icon PNGs under `brand/rendered/` and the social preview in `website/`.

## Repository banner and benchmark graphic

The README pairs the original wordmark with a number line that locates both ½ and 0.5. Its light and dark variants use the portal’s editorial typography. Registry descriptions use the small transparent PNG so their artwork works without theme switching or inline HTML.

Run `python scripts/render_readme.py` from the repository root to regenerate the four standalone SVGs under `brand/readme/`. Use `--check` to verify them. The horizontal bars start at zero and use a linear millisecond scale for every measured serial common batch in the [frozen comparison](../benchmarks/v020-comparison.json). Fraction and Texform have no timing for that shared batch. Each bar uses the recorded duration. Its numeric label shows milliseconds rounded to three decimal places, so even the shortest result can be read at phone widths.
