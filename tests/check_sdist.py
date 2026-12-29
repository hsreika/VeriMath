"""Check the quick start and relative inline documentation links in a built sdist."""

import argparse
from email.parser import BytesParser
from importlib.metadata import version
from pathlib import Path, PurePosixPath
import posixpath
import re
import tarfile
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit


def inspect_archive(path):
    with tarfile.open(path, "r:gz") as archive:
        files = {PurePosixPath(member.name): member for member in archive if member.isfile()}
        root, = {name.parts[0] for name in files}
        contents = {name.relative_to(root) for name in files}
        required = {PurePosixPath(name) for name in ("Cargo.toml", "Cargo.lock", "bindings/Cargo.toml")}
        if not required <= contents or any(name.parts[0] == "bindings-node" for name in contents):
            raise ValueError("Expected the locked Rust and Python workspace without the Node member")
        # These measured rollout records are inputs to test_trl_numeric_choices.
        replay_inputs = {PurePosixPath("benchmarks") / name for name in
                         ("trl-generated-results.json", "trl-device-results.json")}
        if {name for name in contents if name.parts[0] == "benchmarks"} != replay_inputs:
            raise ValueError("The source archive must include exactly the test suite's two rollout records")
        if any(name.suffix.lower() in {".mp4", ".gif", ".cast"} for name in contents):
            raise ValueError("Documentation media belongs in the versioned documentation")
        missing = []
        links = 0
        for name, member in files.items():
            if name.suffix != ".md":
                continue
            source = archive.extractfile(member).read().decode("utf-8")
            for href in re.findall(r"\]\(([^\s)]+)\)", source):
                url = urlsplit(href)
                if url.scheme or url.netloc or not url.path:
                    continue
                links += 1
                target = PurePosixPath(posixpath.normpath(name.parent / unquote(url.path)))
                if target not in files and not any(target in entry.parents for entry in files):
                    missing.append(f"{name.relative_to(root)} -> {href}")
        if missing:
            raise ValueError("Missing documentation targets:\n" + "\n".join(missing))
        notebook = archive.extractfile(f"{root}/examples/quickstart.ipynb").read().decode("utf-8")
        metadata = BytesParser().parsebytes(archive.extractfile(f"{root}/PKG-INFO").read())
        description = metadata.get_payload(decode=True).decode("utf-8")
        install = "python -m pip install verimath"
        if install not in description.splitlines():
            raise ValueError("PyPI quick start must install the public package")
        for href in re.findall(r"\]\(([^\s)]+)\)", description):
            if not href.startswith(("#", "https://")):
                raise ValueError(f"PyPI description links outside its page using a relative URL: {href}")
    return notebook, metadata["Version"], links


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    notebook, package_version, links = inspect_archive(args.archive)
    if version("verimath") != package_version:
        raise ValueError(f"Install verimath {package_version} from the archive before running its notebook")

    import nbformat
    from nbclient import NotebookClient

    document = nbformat.reads(notebook, as_version=4)
    examples = [cell for cell in document.cells if cell.cell_type == "code" and
                "install-release" not in cell.metadata.get("tags", [])]
    if not examples:
        raise ValueError("Quick start has no executable examples")
    expected = {cell.id: cell.outputs for cell in examples}
    for cell in examples:
        cell.outputs = []
        cell.execution_count = None
    with TemporaryDirectory() as directory:
        client = NotebookClient(document, kernel_name="python3", timeout=120,
                                skip_cells_with_tag="install-release", resources={"metadata": {"path": directory}})
        client.execute()
    for cell in examples:
        if cell.execution_count is None or cell.outputs != expected[cell.id]:
            raise ValueError(f"Displayed output differs from execution in notebook cell {cell.id}")
    print(f"Verified {links} local documentation links and {len(examples)} notebook examples in {args.archive.name}")


if __name__ == "__main__":
    main()
