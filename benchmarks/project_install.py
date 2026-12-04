"""Install the public release in a pip application and rebuild a shared uv project."""
import argparse
from hashlib import sha256
from io import BytesIO
import json
import os
from pathlib import Path
import platform
import re
import shlex
from statistics import median
import sys
from tempfile import TemporaryDirectory
from urllib.parse import unquote, urlsplit
from urllib.request import urlopen
from zipfile import ZipFile

from first_verdict import PYPI_INDEX, VERSION, public_wheel_hashes, run

ROOT = Path(__file__).resolve().parents[1]
OTHER = "packaging==24.2"
PROBE = """
from hashlib import sha256
from importlib.metadata import version
from pathlib import Path
import json
import sys
import sysconfig
from packaging.version import Version
from verimath import _native, verify
if sysconfig.get_config_var("Py_GIL_DISABLED"):
    assert not sys._is_gil_enabled()
v = Version(version("verimath"))
assert version("packaging") == "24.2"
assert [verify("1", s).equivalent for s in ("1.0", "2", "x/x")] == [True, False, None]
print(json.dumps([str(v), sha256(Path(_native.__file__).read_bytes()).hexdigest()]))
"""


def python_in(env):
    return env / ("Scripts/python.exe" if os.name == "nt" else "bin/python")


def documented_commands():
    guide = (ROOT/"docs/install.md").read_text(encoding="utf-8")
    blocks = re.findall(r"^~~~(\w+)\n(.*?)^~~~$", guide, re.M | re.S)
    requirements, = [s for lang, s in blocks if lang == "text"]
    pip, uv = [[shlex.split(line) for line in s.splitlines()] for lang, s in blocks if lang == "sh"]
    return requirements, pip, uv


def sync_checkout(author, directory, env, command, expected):
    directory.mkdir()
    lock = (author / "uv.lock").read_bytes()
    (directory / "pyproject.toml").write_bytes((author / "pyproject.toml").read_bytes())
    (directory / "uv.lock").write_bytes(lock)
    isolated = {**env, "UV_CACHE_DIR": str(directory.parent / (directory.name + "-cache"))}
    _, sync = run(["uv", "sync", "--locked"], directory, env=isolated)
    verdict, first = run(command, directory, env=isolated)
    assert verdict.stdout == expected and (directory / "uv.lock").read_bytes() == lock
    return sync, first


def trial(work, manifest, compare_launchers, console_first):
    requirements, pip, uv = documented_commands()
    assert requirements.strip() == "verimath" and uv[0] == ["uv", "add", "verimath"]
    requirements = f"verimath=={VERSION}\n"
    uv[0][-1] = f"verimath=={VERSION}"
    env = {k: v for k, v in os.environ.items()
           if not k.startswith(("PIP_", "UV_")) and k not in ("VIRTUAL_ENV", "PYTHONPATH")}
    env.update(PIP_DISABLE_PIP_VERSION_CHECK="1", PIP_CONFIG_FILE=os.devnull, PIP_NO_CACHE_DIR="1",
               PIP_INDEX_URL=PYPI_INDEX, UV_DEFAULT_INDEX=PYPI_INDEX, UV_CACHE_DIR=str(work/"author-cache"),
               UV_PYTHON=sys.executable, UV_PYTHON_DOWNLOADS="never", UV_LINK_MODE="copy")
    pip_project = work/"pip-project"
    pip_project.mkdir()
    (pip_project/"requirements.txt").write_text(OTHER+"\n"+requirements, encoding="utf-8")
    venv = pip_project/".venv"
    _, create = run([sys.executable, "-I", "-m", "venv", venv], pip_project, env=env)
    python = python_in(venv)
    _, install = run([python, *pip[0][1:]], pip_project, env={**env, "PIP_REPORT": str(pip_project/"report.json")})
    verdict, first = run([python, *pip[1][1:]], pip_project, env=env)
    assert json.loads(verdict.stdout)["status"] == "equivalent"
    installed = {r["metadata"]["name"]: r["download_info"] for r in json.loads((pip_project/"report.json").read_bytes())["install"]}
    assert urlsplit(installed["packaging"]["url"]).hostname == "files.pythonhosted.org"
    wheel_url = installed["verimath"]["url"]
    wheel = unquote(urlsplit(wheel_url).path.rsplit("/", 1)[-1])
    assert urlsplit(wheel_url).hostname == "files.pythonhosted.org" and wheel in manifest
    digest = installed["verimath"]["archive_info"]
    reported_hash = digest.get("hashes", {}).get("sha256") or digest.get("hash", "").removeprefix("sha256=")
    probe, _ = run([python, "-I", "-c", PROBE], pip_project, env=env)
    version, native = json.loads(probe.stdout)
    assert version == VERSION
    if reported_hash:
        assert reported_hash == manifest[wheel]
    else:
        # Some bundled pip versions omit the wheel digest from installation reports.
        with urlopen(wheel_url, timeout=60) as response:
            data = response.read()
        assert sha256(data).hexdigest() == manifest[wheel]
        with ZipFile(BytesIO(data)) as archive:
            module, = (p for p in archive.namelist() if p.startswith("verimath/_native.") and p.endswith((".so", ".pyd")))
            assert sha256(archive.read(module)).hexdigest() == native

    author, checkout = work/"author", work/"checkout"
    author.mkdir()
    project = f'[project]\nname="grading-example"\nversion="0.1.0"\nrequires-python=">=3.10"\ndependencies=["{OTHER}"]\n\n'
    (author/"pyproject.toml").write_text(project, encoding="utf-8")
    _, add = run(uv[0], author, env=env)
    first_uv, uv_first = run(uv[1], author, env=env)
    assert first_uv.stdout == verdict.stdout
    lock = (author/"uv.lock").read_bytes()
    urls = re.findall(r'url = "([^"]+\.whl)"', lock.decode())
    wheel_urls = {url for url in urls if url.rsplit("/", 1)[-1].startswith("verimath-")}
    assert {u.rsplit("/", 1)[-1] for u in wheel_urls} == set(manifest)
    assert all(urlsplit(u).hostname == "files.pythonhosted.org" for u in urls)

    commands = [(checkout, uv[1])]
    if compare_launchers:
        commands.append((work/"console", ["uv", "run", "--locked", "verimath", "1/2", "0.5"]))
        if console_first:
            commands.reverse()
    times = {path.name: sync_checkout(author, path, env, command, first_uv.stdout) for path, command in commands}
    sync, repeat = times["checkout"]
    check, _ = run([python_in(checkout/".venv"), "-I", "-c", PROBE], checkout, env=env)
    assert json.loads(check.stdout) == [version, native]
    # Simulate a fresh resolution using only the configuration the author committed.
    resolve = work/"resolve"
    resolve.mkdir()
    (resolve/"pyproject.toml").write_bytes((author/"pyproject.toml").read_bytes())
    run(["uv", "lock"], resolve, env={**env, "UV_CACHE_DIR": str(work/"resolve-cache")})
    assert (resolve/"uv.lock").read_bytes() == lock
    seconds = dict(pip_create=create, pip_install=install, pip_first_verdict=first,
                   pip_total=create+install+first, uv_add=add, uv_first_verdict=uv_first,
                   uv_author_total=add+uv_first, uv_locked_sync=sync, uv_checkout_first_verdict=repeat,
                   uv_checkout_total=sync+repeat)
    if compare_launchers:
        seconds["uv_console_first_verdict"] = times["console"][1]
    return dict(wheel=wheel, sha256=manifest[wheel], locked_wheels=len(wheel_urls), native_sha256=native,
                checkout_order=list(times), seconds=seconds)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--trials", type=int, default=3)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--compare-launchers", action="store_true",
                        help="also time the console entry point in a second fresh checkout")
    args = parser.parse_args()
    if args.trials < 1:
        parser.error("--trials must be positive")
    manifest = public_wheel_hashes()
    trials = []
    for i in range(args.trials):
        with TemporaryDirectory() as directory:
            result = trial(Path(directory).resolve(), manifest, args.compare_launchers, i % 2 == 1)
        trials.append(result)
        print(f"Trial {i+1}: verified {result['wheel']} alongside {OTHER}; {result['locked_wheels']} wheels in the lock.", flush=True)
    timing = {k: median([r["seconds"][k] for r in trials]) for k in trials[0]["seconds"]}
    print("Median seconds to first verdict:", {k: round(v, 3) for k, v in timing.items() if k.endswith("total")})
    if args.output:
        uv, _ = run(["uv", "--version"], Path.cwd())
        report = dict(platform=platform.platform(), python=platform.python_version(), uv=uv.stdout.decode().strip(),
                      release=VERSION, other_dependency=OTHER, trials=trials, median_seconds=timing)
        args.output.write_text(json.dumps(report, indent=2)+"\n", encoding="utf-8")


if __name__ == "__main__":
    main()
