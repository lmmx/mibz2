"""Match disposable builds to the published inputs, including all unchanged production paths."""
from hashlib import sha256
import io
from pathlib import Path
import subprocess
import sys
import tarfile

from receipts import table
from stage import ROOT, BASE, HERE, SOURCES


def tag():
    arc = subprocess.check_output(["git", "archive", BASE, "--", *SOURCES], cwd=ROOT)
    with tarfile.open(fileobj=io.BytesIO(arc)) as t:
        return {p.name: t.extractfile(p).read() for p in t if p.isfile()}


def digit(raw):
    return sha256(raw).hexdigest()


def inventory(w):
    original = tag()
    common = {"src/open.rs", "src/open/out_tail_tour.rs"}
    changes = {"base": set(),
               "q": common | {"src/open/out_tail_tour/retired.rs", "src/settled_ranks_test.rs"},
               "overlay": common | {"src/open/out_tail_tour/overlay.rs", "Cargo.toml", "Cargo.lock"}}
    results = []
    for arm, expected in changes.items():
        root = w / arm
        data = {p.relative_to(root).as_posix(): p.read_bytes()
                for name in SOURCES for p in [root / name, *(root / name).rglob("*")] if p.is_file()}
        # Only the check harness differs between the two export arrangements.
        if "examples/reader.rs" in data:
            assert data.pop("examples/reader.rs") == (HERE / "reader.rs").read_bytes()
        assert original.keys() <= data.keys()
        actual = {k for k, v in data.items() if original.get(k) != v}
        assert expected == actual, (arm, actual ^ expected)
        if arm == "overlay":
            assert data["Cargo.lock"].replace(b' "bytemuck",\n', b"", 1) == original["Cargo.lock"]
            assert data["Cargo.toml"].replace(b'bytemuck = "=1.25.2"\n', b"", 1) == original["Cargo.toml"]
        if arm != "base":
            mod = "retired.rs" if arm == "q" else "overlay.rs"
            body = data["src/open/out_tail_tour/"+mod]
            assert body == (HERE / mod).read_bytes() and b"#![forbid(unsafe_code)]" in body
            for k in common:
                assert [s for s in original[k].splitlines() if b"unsafe" in s] == [
                    s for s in data[k].splitlines() if b"unsafe" in s]
        h = sha256()
        for path, raw in sorted(data.items()):
            h.update(path.encode() + b"\0" + sha256(raw).digest())
        results.append([arm, len(data), "all", h.hexdigest()])
        for path in sorted(actual | {"examples/ab.rs", "src/placed/contiguous.rs"}):
            results.append([arm, 1, path, digit(data[path])])
    table("sources.tsv", "arm files path sha256", results)


if __name__ == "__main__":
    inventory(Path(sys.argv[1]))
