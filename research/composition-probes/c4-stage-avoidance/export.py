"""Only add read-only observation to a disposable export. No change to released paths."""

import hashlib
import shutil
import subprocess
import sys
from pathlib import Path

P = Path(__file__).resolve().parent
ROOT = P.parents[2]
TAG = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
PRIOR = "880a799eabb4301ed24dc615050657704afd1b06"
OLD = "research/composition-probes/c4-whole-service"


def original(path):
    """Return one file from the prior C4 investigation at its frozen commit."""
    return subprocess.check_output(["git", "show", f"{PRIOR}:{OLD}/{path}"], cwd=ROOT)


def sha(p):
    """Hash a file without loading it into RAM."""
    with p.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def replace(src, a, b):
    """Apply a single exact observation hook to the disposable export."""
    original_text = src.read_text()
    assert original_text.count(a) == 1, (src, a)
    src.write_text(original_text.replace(a, b))


def main(dst):
    """Check release tags, export the decoder and instrument its read-only seams."""
    for tag in ("v0.5.42", "py-0.5.42"):
        assert (
            subprocess.check_output(["git", "rev-parse", tag + "^{}"], cwd=ROOT, text=True).strip()
            == TAG
        )
    dst.mkdir(parents=True, exist_ok=False)
    files = "Cargo.toml Cargo.lock rust-toolchain.toml README.md examples benches tests src".split()
    raw = subprocess.check_output(["git", "archive", TAG, *files], cwd=ROOT)
    subprocess.run(["tar", "xf", "-", "-C", dst], input=raw, check=True)
    src = dst / "src"
    before = {x: x.read_bytes() for x in src.rglob("*.rs")}
    (dst / "examples/c4probe.rs").write_bytes(original("probe.rs"))
    shutil.copyfile(P / "observe.rs", src / "open/observe.rs")
    seam = "        Some((stats, r.mark, bits))"
    replace(src / "open.rs", seam, "        observe::capture(r, queues, self, bits);\n" + seam)
    with (src / "open.rs").open("a") as f:
        f.write("\npub(crate) mod observe;\n")
    # Expose the existing test reader to the hook without changing the cursor.
    m = "    pub(crate) fn ranks<Q: Chunks + ?Sized>"
    replace(src / "open/outq.rs", "    #[cfg(test)]\n" + m, m)
    k = "Work::Plan(i, mut buf) => {"
    replace(
        src / "placed/contiguous.rs",
        k,
        k + "\n                    crate::open::observe::PLACE.set(i);",
    )
    after = {x: x.read_bytes() for x in src.rglob("*.rs")}
    paths = sorted(x for x in after if before.get(x) != after[x])
    assert len(paths) == 4
    for x in paths:
        if x in before:
            assert [l for l in before[x].splitlines() if b"unsafe" in l] == [
                l for l in after[x].splitlines() if b"unsafe" in l
            ]
        else:
            assert b"#![forbid(unsafe_code)]" in after[x]
        print(sha(x), x.relative_to(dst))
    assert b"#![forbid(unsafe_code)]" in (dst / "examples/c4probe.rs").read_bytes()
    print(sha(dst / "examples/c4probe.rs"), "examples/c4probe.rs", PRIOR)
    print("Pinned release", TAG, "unchanged unsafe lines")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
