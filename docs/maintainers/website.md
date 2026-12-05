# Documentation architecture

The portal renders the repository’s Markdown with a small Python build, native MathML, Pygments and the actual WebAssembly bundle. It preserves existing HTML and Markdown paths, the GitHub Pages base path, historical data downloads and the checksum-pinned offline checker. A candidate preview can use freshly built assets without publishing them.

## Build and check

Install the hash-pinned dependencies in `website/requirements.txt`, then run the following from the repository root. The public build checks both released artifact hashes before rendering.

~~~sh
python scripts/build_site.py .tools/site
python scripts/check_site_links.py .tools/site
python tests/check_site.py --site .tools/site
~~~

The browser test needs Playwright and its Chromium browser. The release-site test also exercises Firefox and WebKit. CI attaches the temporary validation screenshots to the workflow.

## Current and historical routes

Current user guides, runnable workflows and release evidence enter search and the sitemap. Maintainer procedures have a dedicated navigation section. Historical study pages retain their old HTML, headings, Markdown and linked downloads. The builder first reads the pinned post-release commit from local Git objects. A shallow checkout downloads the same source snapshot from GitHub. Both paths verify the same content digest before serving it. No archive program runs during rendering. Historical pages are marked for readers and excluded from search indexing. [Historical research and source revision](../research-history.md)
