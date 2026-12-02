# Install VeriMath in a Python project

The public RC33 release provides wheels for regular CPython 3.10+ and free-threaded CPython 3.14 and 3.15 on Windows x64, Apple Silicon macOS 11+, and Linux x86-64 or ARM64 with glibc 2.17+. The wheels include the Python library and the command-line grader. [Release files and checksums](https://github.com/hsreika/VeriMath/releases/tag/v0.1.0-rc.33) · [Source builds and newer features](../README.md#choose-a-build)

## With pip

In a new project, run `python -m venv .venv`. Activate it with `.\.venv\Scripts\Activate.ps1` in PowerShell or `source .venv/bin/activate` in bash or zsh. If your project already has an active environment, use it.

Add these two lines to the project's `requirements.txt`. The first tells pip where the released wheels are. Keep any existing dependencies in the file.

~~~text
--find-links https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33
verimath==0.1.0rc33
~~~

~~~sh
python -m pip install -r requirements.txt
python -m verimath "1/2" "0.5"
~~~

Commit `requirements.txt` so a fresh environment can repeat the install. Pip considers the release page alongside the project's usual package index. [Pip requirements files](https://pip.pypa.io/en/stable/reference/requirements-file-format/)

## With uv

Start in a directory with a `pyproject.toml`. Use `uv init --bare` to create one for a new application. Add these settings to the file. If `[tool.uv.sources]` already exists, add the `verimath` entry to that table.

~~~toml
[tool.uv.sources]
verimath = { index = "verimath-release" }

[[tool.uv.index]]
name = "verimath-release"
url = "https://github.com/hsreika/VeriMath/releases/expanded_assets/v0.1.0-rc.33"
format = "flat"
explicit = true
~~~

~~~sh
uv add verimath==0.1.0rc33
uv run --locked python -m verimath "1/2" "0.5"
~~~

Commit `pyproject.toml` and `uv.lock`. On another supported machine, run `uv sync --locked`. The release page supplies VeriMath, other dependencies use their configured indexes, and uv selects the wheel for the local interpreter. Keeping the source in `pyproject.toml` also lets a teammate regenerate the lock from scratch. [uv package indexes](https://docs.astral.sh/uv/concepts/indexes/)

Both examples print an `equivalent` verdict. To grade a model's worked solution or inspect an ungraded answer, use the Python guide. [Choose a grading rule](python.md#choose-a-grading-rule) · [CLI examples](cli.md) · [Installation timings and recording](../benchmarks/README.md#installing-in-a-shared-project)
