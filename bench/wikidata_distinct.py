"""The distinct-block Wikidata corpus: the complete blocks of a dated dump's first 256 MiB
(bench/wikidata-distinct.json pins the dump, each 32 MiB chunk's offset and SHA-256, the
prefix's and the corpus's SHA-256). Every block differs, where wikidata-x4 repeats the
windows of bench/wikidata.json four times.

- `fetch SPEC DIR`: each chunk into DIR as <name>.bin, kept if already there with its
  SHA-256; else read from the repository's `bench-data` branch (where the Benchmark Data
  workflow keeps them), else from the dump by an HTTP byte range, and checked. Prints
  where the chunks came from: "kept", "bench-data" or "dumps.wikimedia.org".
- `build SPEC DIR CUT_EXE OUT`: the chunks one after another (the prefix, its SHA-256
  checked), cut by examples/cut.rs to its first `keep_blocks` blocks as one stream in OUT,
  and OUT's SHA-256 checked against the spec's.
- `readme SPEC`: this corpus's section of the `bench-data` branch's README.

Wikimedia serves a dated dump for about six weeks; after that only `bench-data` has it.
"""

import hashlib
import json
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path


def sha256(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as f:
        while b := f.read(1 << 22):
            h.update(b)
    return h.hexdigest()


def missing(spec: dict, out: Path) -> list:
    return [
        c
        for c in spec["chunks"]
        if not (
            (out / f"{c['name']}.bin").exists() and sha256(out / f"{c['name']}.bin") == c["sha256"]
        )
    ]


def from_bench_data(spec: dict, out: Path) -> bool:
    """The chunks from origin's bench-data branch, if it has them (False if not)."""
    ref = "refs/remotes/origin/bench-data"
    if subprocess.run(
        ["git", "fetch", "-q", "origin", f"bench-data:{ref}"], capture_output=True
    ).returncode:
        return False
    with tempfile.TemporaryDirectory() as tmp:
        arc = subprocess.run(["git", "archive", ref, spec["chunks_dir"]], capture_output=True)
        if arc.returncode:
            return False
        subprocess.run(["tar", "-x", "-C", tmp], input=arc.stdout, check=True)
        got = Path(tmp) / spec["chunks_dir"]
        for c in spec["chunks"]:
            src = got / f"{c['name']}.bin"
            if src.exists() and sha256(src) == c["sha256"]:
                (out / src.name).write_bytes(src.read_bytes())
    return True


def fetch(spec: dict, out: Path) -> None:
    out.mkdir(parents=True, exist_ok=True)
    todo = missing(spec, out)
    if not todo:
        print("kept")
        return
    if from_bench_data(spec, out) and not (todo := missing(spec, out)):
        print("bench-data")
        return
    for c in todo:
        end = c["offset"] + c["length"] - 1
        req = urllib.request.Request(
            spec["url"],
            headers={
                "Range": f"bytes={c['offset']}-{end}",
                "User-Agent": "mibz2 benchmark (https://github.com/lmmx/mibz2)",
            },
        )
        for attempt in range(4):
            try:
                with urllib.request.urlopen(req, timeout=120) as r:
                    data = r.read()
                break
            except OSError as e:
                if attempt == 3:
                    sys.exit(f"{c['name']}: {spec['url']} bytes {c['offset']}-{end}: {e}")
                time.sleep(5 * (attempt + 1))
        if hashlib.sha256(data).hexdigest() != c["sha256"]:
            sys.exit(f"{c['name']}: the bytes read do not have the chunk's SHA-256")
        (out / f"{c['name']}.bin").write_bytes(data)
    print("dumps.wikimedia.org")


def build(spec: dict, chunks: Path, exe: str, out: Path) -> None:
    with tempfile.TemporaryDirectory() as tmp:
        prefix = Path(tmp) / "prefix.bz2"
        with open(prefix, "wb") as f:
            for c in spec["chunks"]:
                f.write((chunks / f"{c['name']}.bin").read_bytes())
        if sha256(prefix) != spec["prefix_sha256"]:
            sys.exit(f"{chunks}: the chunks are not the prefix ({spec['prefix_sha256']})")
        subprocess.run(
            [exe, str(prefix), str(out), str(spec["keep_blocks"])], check=True, stdout=sys.stderr
        )
    if sha256(out) != spec["corpus_sha256"]:
        sys.exit(f"{out}: not the corpus's SHA-256 ({spec['corpus_sha256']})")
    print(f"{out}: {out.stat().st_size} bytes, SHA-256 checked", file=sys.stderr)


def readme(spec: dict) -> None:
    print(f"""## {spec["chunks_dir"]}

The first {spec["prefix_bytes"]:,} bytes of `{spec["dump"]}` ({spec["dump_bytes"]:,} bytes,
SHA-1 `{spec["dump_sha1"]}`, from {spec["url"]}), as {len(spec["chunks"])} chunks.
{spec["about"]} `wikidata-distinct.json` beside them (the repository's `bench/wikidata-distinct.json`) holds
each chunk's offset and SHA-256, the prefix's and the corpus's SHA-256, and the corpus's
decoded size and SHA-256.

Wikidata's data is CC0.""")


def main() -> None:
    mode, spec = sys.argv[1], json.loads(Path(sys.argv[2]).read_text())
    if mode == "fetch":
        fetch(spec, Path(sys.argv[3]))
    elif mode == "readme":
        readme(spec)
    elif mode == "build":
        build(spec, Path(sys.argv[3]), sys.argv[4], Path(sys.argv[5]))
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
