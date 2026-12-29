"""Prepare frozen, separately linked ab children and record disassembly with the host facts."""

from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
PROBE = HERE.parent
ROOT = PROBE.parents[2]
PLAN = ROOT / "bench/cooperative/bench-seq-rank-settle-i9.json"
DATA = "21f17ee6f953542e4b5af5fb3642739f47c90245"
TEXT = "88178376434fea67bcdb08db1eecc4f73f2ed1f6"
PREFIX = Path("prefix/wikidata-20261214")
CARGO = ["cargo", "build", "--locked", "--release", "-j2"]
JCC = "-C llvm-args=-x86-branches-within-32B-boundaries"


def git(*args):
    """Use the repository containing the probe, never a generated source tree."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def fetch(sha):
    """Fetch a missing object by exact id only."""
    if subprocess.run(
        ["git", "cat-file", "-e", sha + "^{commit}"], cwd=ROOT, stderr=subprocess.DEVNULL
    ).returncode:
        # Keep a validation checkout shallow without truncating a full clone.
        shallow = git("rev-parse", "--is-shallow-repository").strip() == b"true"
        git("fetch", "--quiet", "--no-tags", *(["--depth=1"] if shallow else []), "origin", sha)


def digest(path):
    """Hash inputs or executables without bringing them all into memory."""
    h = hashlib.sha256()
    with path.open("rb") as f:
        for b in iter(lambda: f.read(1024 * 1024), b""):
            h.update(b)
    return h.hexdigest()


def checked(cmd, where, **env):
    """Leave stdout for the ab wire protocol."""
    subprocess.run(cmd, cwd=where, env={**os.environ, **env}, stdout=sys.stderr, check=True)


def check_sources(plan):
    """The candidate pin defines a source overlay, not an installed decoder."""
    if not __debug__:
        raise ValueError("build checks require Python assertions")
    for name, sha in plan["sources"].items():
        if digest(ROOT / name) != sha:
            raise ValueError(f"source drift in {name}")
    # Reject a plan that describes different sources from the actual overlay.
    text = (PROBE / "overlay.py").read_text()
    pins = {
        "base": plan["roles"]["baseline"],
        "proposal": plan["roles"]["reference"],
        "fork": plan["fork"],
    }
    for key, sha in pins.items():
        if f'{key} = "{sha}"' not in text.splitlines():
            raise ValueError(f"wrong overlay pin for {key}")
    for sha in [*plan["roles"].values(), plan["fork"]]:
        fetch(sha)
    for name in plan["overlay"]:
        if (PROBE / name).read_bytes() != git(
            "show", plan["roles"]["candidate"] + ":" + str((PROBE / name).relative_to(ROOT))
        ):
            raise ValueError(f"overlay differs from frozen candidate in {name}")


def warm_cache(work):
    """Build both stock and survivor with identical targets. Never time a cargo invocation."""
    for v in ("base", "lazy"):
        checked([sys.executable, PROBE / "overlay.py", work / v, v], ROOT)
    for v in ("base", "lazy"):
        src = work / v
        for layout, flags in (("default", ""), ("jcc", JCC)):
            args = [*CARGO, "--example", "ab"]
            if (v, layout) == ("base", "default"):
                args += ["--example", "cut"]
            checked(args, src, CARGO_TARGET_DIR=str(work / f"{v}-{layout}"), RUSTFLAGS=flags)
    report = subprocess.check_output(
        [sys.executable, PROBE / "machine.py", work, "--ab", "lazy"], cwd=ROOT, text=True
    )
    (work / "disassembly.txt").write_text(report)
    files = [
        work / f"{v}-{layout}/release/examples/ab"
        for v in ("base", "lazy")
        for layout in ("default", "jcc")
    ]
    files.extend((work / "base-default/release/examples/cut", work / "disassembly.txt"))
    (work / "artifacts.json").write_text(
        json.dumps({str(f.relative_to(work)): digest(f) for f in files})
    )


def generate_guards(work, dest):
    """Exercise ab's actual pinned-tree reader and check all six scale-16 files."""
    fetch(TEXT)
    exe = work / "base-default/release/examples/ab"
    # ab runs git -C env!("CARGO_MANIFEST_DIR"). Let git see the enclosing
    # repository even on a workstation where target/ is a separate mount.
    repo = os.fsdecode(git("rev-parse", "--absolute-git-dir").strip())
    checked([exe, "gen", dest, "16"], ROOT, GIT_DIR=repo)
    for name in ("text", "records", "random", "onebyte", "pattern", "runs"):
        sha = (HERE / "inputs" / f"{name}.sha256").read_text().strip()
        if digest(dest / f"{name}.bz2") != sha:
            raise ValueError(f"unexpected generated guard: {name}")


def prepare_inputs(work):
    """Generate the pinned scale-16 files and distinct stream once, outside the children."""
    out = work / "in"
    exe = work / "base-default/release/examples"
    if not out.exists():
        with tempfile.TemporaryDirectory(dir=work) as name:
            t = Path(name)
            generate_guards(work, t)
            prefix = ROOT / PREFIX
            if not prefix.is_dir():
                fetch(DATA)
                with subprocess.Popen(
                    ["git", "archive", DATA, str(PREFIX)], cwd=ROOT, stdout=subprocess.PIPE
                ) as archive:
                    subprocess.run(["tar", "xf", "-"], cwd=t, stdin=archive.stdout, check=True)
                    if archive.wait():
                        raise ValueError("missing prefix archive")
                prefix = t / PREFIX
            checked(
                [
                    sys.executable,
                    "bench/wikidata_distinct.py",
                    "build",
                    "bench/wikidata-distinct.json",
                    prefix,
                    exe / "cut",
                    t / "distinct.bz2",
                ],
                ROOT,
            )
            staged = t / "checked"
            staged.mkdir()
            for descriptor in (HERE / "inputs").glob("*.sha256"):
                path = t / (descriptor.stem + ".bz2")
                if digest(path) != descriptor.read_text().strip():
                    raise ValueError(path)
                path.rename(staged / path.name)
            staged.rename(out)
    inputs = {}
    for descriptor in (HERE / "inputs").glob("*.sha256"):
        path = out / (descriptor.stem + ".bz2")
        inputs[path.name] = digest(path)
        if inputs[path.name] != descriptor.read_text().strip():
            raise ValueError(path)
    return inputs


def cache_dir():
    """One immutable build cache per dispatch head and compiler."""
    for k in (
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_TARGET_DIR",
        "CARGO_ENCODED_RUSTFLAGS",
        "RUSTFLAGS",
        "AB_READ_BUF",
        "AB_SHA256",
        "AB_WALK_STATS",
        "AB_CENSUS_MS",
        "AB_SAMPLE_MS",
        "AB_OUT_DIR",
    ):
        os.environ.pop(k, None)
    os.environ["RUSTUP_TOOLCHAIN"] = "1.99.1"
    os.environ.pop("PYTHONOPTIMIZE", None)
    head = git("rev-parse", "HEAD").decode().strip()
    return ROOT / "target" / "seq-rank-settle-i9" / head


def prepared(work, plan, data):
    """Refuse a stale executable instead of rebuilding it between arms."""
    check_sources(plan)
    if not work.exists():
        # The stock generator embeds its absolute Cargo source directory.
        # Moving the completed build would break ab gen on the first batch.
        work.mkdir(parents=True)
        try:
            warm_cache(work)
            (work / "build-root").write_bytes(os.fsencode(work.resolve()))
        except BaseException:
            shutil.rmtree(work)
            raise
    # Published last. An interrupted or relocated build is never reused.
    if (work / "build-root").read_bytes() != os.fsencode(work.resolve()):
        raise ValueError("build cache moved")
    files = json.loads((work / "artifacts.json").read_text())
    wanted = {
        f"{v}-{layout}/release/examples/ab"
        for v in ("base", "lazy")
        for layout in ("default", "jcc")
    }
    if files.keys() != wanted | {"base-default/release/examples/cut", "disassembly.txt"}:
        raise ValueError("incomplete artifact manifest")
    for file, sha in files.items():
        if digest(work / file) != sha:
            raise ValueError(file)
    return {
        "artifacts": files,
        "disassembly": (work / "disassembly.txt").read_text(),
        "inputs": prepare_inputs(work) if data else {},
    }
