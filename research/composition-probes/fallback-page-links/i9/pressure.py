"""Fast smoke check or one preregistered exploratory comparison. Run from the repo root."""

import bz2
import hashlib
import os
from pathlib import Path
import random
import shutil
import subprocess as sp
import sys
import tempfile

D = Path(__file__).resolve().parents[1]
PINS = {
    "src": "f53327c5aaccd36736b41a7d5b5d75fb543973c3",
    "Cargo.toml": "4fbb9ca3cdbb3fa130a422843ce3d0b3e747c8be",
    "Cargo.lock": "8197f25b363934745a158670505ef2e63fd54d2a",
    "rust-toolchain.toml": "9ee8d3dc265028f3c048b0e8688e2032c3b06aa7",
}


def require(ok, why):
    """Refuse a broken precondition even under Python optimization."""
    if not ok:
        raise ValueError(why)


def capture(*args):
    """Return a checked command's standard output as text."""
    return sp.check_output(args, text=True).strip()


def run(*args, **kw):
    """Run a command with its return status enforced."""
    return sp.run(args, check=True, **kw)


def digest(p):
    """Hash a file in bounded space."""
    with p.open("rb") as f:
        h = hashlib.sha256()
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def build(s):
    """Build release and candidate trees and inspect both sets of hot kernels."""
    for f, h in PINS.items():
        require(capture("git", "rev-parse", "HEAD:" + f) == h, "wrong release input " + f)
    require(capture("rustc", "-V").startswith("rustc 1.99.1 "), "toolchain")
    require(
        not os.environ.get("RUSTFLAGS") and not os.environ.get("CARGO_ENCODED_RUSTFLAGS"),
        "unexpected flags",
    )
    for arm in ("base", "guarded", "laps-count"):
        run(sys.executable, D / "build.py", s, arm, "HEAD", "--pressure")
    reports = []
    for arm in ("base", "guarded"):
        code = capture(sys.executable, D / "codegen.py", s / arm)
        # The dispatcher is sometimes inlined. Check the actual kernels on
        # each arm independently, including the path unique to guarded.
        for name in (
            "room_segments::<32, 1, true>",
            "fill_avx2_trusted>",
            "prefetcht0",
            "vpbroadcastd",
            "vpaddd",
        ):
            require(name in code, arm + ": missing " + name)
        require(("bwt::laps::invert>" in code) == (arm == "guarded"), "wrong sparse path")
        reports.append(code)
    return "\n".join(reports) + "\n"


def inputs(s, smoke):
    """Prepare independent output references and validate physical corpus hashes."""
    data = s / "data"
    data.mkdir()
    if smoke:
        for label, raw in [
            ("phase", bytes(range(238)) * 4401),
            ("text", random.Random(1).randbytes(90000)),
        ]:
            (data / (label + ".bz2")).write_bytes(bz2.compress(raw, 6))
            (data / (label + ".out")).write_bytes(raw)
        return ("phase", "text")
    run(sys.executable, D / "inputs.py", data, "pressure")
    wd = Path("corpora/wikidata.bz2")
    if (
        wd.is_file()
        and digest(wd) == "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915"
    ):
        shutil.copyfile(wd, data / "wikidata.bz2")
    else:
        run(
            "cargo",
            "build",
            "--locked",
            "--release",
            "--example",
            "windows",
            "--target-dir",
            s / "cut",
        )
        run(
            sys.executable,
            "bench/wikidata.py",
            "build",
            "bench/wikidata.json",
            "windows/wikidata-20261019",
            s / "cut/release/examples/windows",
            data / "wikidata.bz2",
        )
    names = ("text", "pattern", "phase", "wikidata")
    hashes = {
        n: h
        for h, n in (x.split() for x in (D / "results/corpora.sha256").read_text().splitlines())
    }
    for label in names:
        src = data / (label + ".bz2")
        out = data / (label + ".out")
        require(digest(src) == hashes[src.name], label + " input")
        with out.open("xb") as f:
            run("lbzip2", "-dc", "-n2", src, stdout=f)
        require(digest(out) == hashes[out.name], label + " output")
        print(digest(src), src.name, digest(out), out.name)
    return names


def routes(s, labels, smoke):
    """Check exact entry and success counts in a separate diagnostic binary."""
    output = []
    for label in labels:
        ref = s / "data" / (label + ".out")
        for w in ("w6", "w10", "10"):
            args = [ref.with_suffix(".bz2"), w, str(ref.stat().st_size), ref]
            r = run(s / "laps-count", *args, capture_output=True, text=True)
            lines = r.stderr.splitlines()
            need = {"pattern": 112, "phase": 2 if smoke else 88}.get(label, 0)
            require(
                len(lines) == need
                and all(x.startswith("L ") and x.endswith(" true") for x in lines),
                f"unexpected route {label} {w} {len(lines)}",
            )
            output.append(f"{label} {w} {len(lines)} {r.stdout.strip()}")
            if smoke:
                for a in ("base", "guarded"):
                    run(s / a, *args)
    return "\n".join(output) + "\n"


def errors(s):
    """Compare error traces including all bytes returned before each failure."""
    run(sys.executable, D / "corrupt.py", s / "errors")
    for a in ("base", "guarded"):
        dst = s / (a + ".errors")
        with dst.open("xb") as f:
            run(s / (a + "-errors"), *sorted((s / "errors").glob("*.bz2")), stdout=f)
        print(digest(dst), dst.name)
    run("cmp", s / "base.errors", s / "guarded.errors")


def main():
    """Run either a validator on generated inputs or the registered workstation cells."""
    if sys.argv[1:] == ["validate"]:
        with tempfile.TemporaryDirectory() as tmp:
            s = Path(tmp)
            print(build(s))
            print(routes(s, inputs(s, True), True))
    elif len(sys.argv) == 4 and sys.argv[1] == "run":
        s, out = map(Path, sys.argv[2:])
        s.mkdir()
        (out / "disassembly.txt").write_text(build(s))
        labels = inputs(s, False)
        (out / "routes.txt").write_text(routes(s, labels, False))
        errors(s)
        run(
            sys.executable,
            D / "panel.py",
            s,
            out / "workers.tsv",
            "12",
            ",".join(labels),
            "w6,w10,10",
            "guarded",
        )
    else:
        raise ValueError("validate or run SCRATCH OUTPUT")


if __name__ == "__main__":
    main()
