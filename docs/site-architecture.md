# Documentation architecture

The portal renders the repository’s Markdown with a small Python build, native MathML, Pygments and the actual WebAssembly bundle. It preserves existing HTML and Markdown paths, the GitHub Pages base path, historical data downloads and the checksum-pinned offline checker. A candidate preview can use freshly built assets without publishing them.

[Starlight](https://starlight.astro.build/) offers ready-made navigation, search and themes. [VitePress](https://vitepress.dev/) offers similar facilities via Vue. Both would add a JavaScript documentation toolchain and require adapting the existing recursive archive and version checks. Retaining the static generator keeps historical URLs and three build-time Python dependencies. The tradeoff is that navigation, keyboard behavior and search remain project-owned and require browser tests.

[uv](https://docs.astral.sh/uv/) and [Elysia](https://elysiajs.com/table-of-content) informed the progression from installation to reference. [Typst](https://typst.app/) and [Linear](https://linear.app/) informed the decision to show the working verifier on the landing page. The separate research and language references follow patterns used by [Polars](https://pola.rs/) and the direct playground entry used by [Biome](https://biomejs.dev/). Original VeriMath assets supply the visual identity.
