# Install VeriMath in a Python project

PyPI provides wheels for regular CPython 3.10+ and free-threaded CPython 3.14 and 3.15 on Windows x64, Apple Silicon macOS 11+, and Linux x86-64 or ARM64 with glibc 2.17+. Each wheel includes the Python library and command-line grader. [Stable files and checksums](https://pypi.org/project/verimath/0.1.0/#files) · [Build options](../README.md#choose-a-build)

## With pip

In a new project, run `python -m venv .venv`. Activate it with `.\.venv\Scripts\Activate.ps1` in PowerShell or `source .venv/bin/activate` in bash or zsh. If your project already has an active environment, use it.

Add VeriMath to the project's `requirements.txt` alongside its other dependencies.

~~~text
verimath
~~~

~~~sh
python -m pip install -r requirements.txt
python -m verimath "1/2" "0.5"
~~~

For reproducible research, pin the tested version in your requirements and record the interpreter and platform. [Pip requirements files](https://pip.pypa.io/en/stable/reference/requirements-file-format/)

## With uv

Start in a directory with a `pyproject.toml`, or use `uv init --bare` to create a project.

~~~sh
uv add verimath
uv run --locked python -m verimath "1/2" "0.5"
~~~

Commit `pyproject.toml` and `uv.lock`. On another supported machine, run `uv sync --locked` to select the wheel for that interpreter.

Both examples print an `equivalent` verdict. To grade a model's worked solution or inspect an ungraded answer, use the Python guide. [Choose a grading rule](python.md#choose-a-grading-rule) · [CLI examples](cli.md) · [Installation timings and recording](../benchmarks/README.md#installing-in-a-shared-project)
