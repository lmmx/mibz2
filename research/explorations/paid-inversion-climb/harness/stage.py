#!/usr/bin/env python3
"""stage.py PIN OUT [PATCH.py ...]: a copy of the decoder at PIN in OUT, for timing and exactness.

The copy gains `mibz2::pic_direct(data, workers)` (the whole-call direct route, forced at
`workers` workers, as `decode_parallel_direct` runs it once admitted: fresh contiguous output, the
production refusals and errors) and `examples/pic_call.rs` (one call in one fresh process).
Each PATCH.py is then run as `python3 PATCH.py OUT` and must edit only OUT, through `once()`
style exact single-match replacements; a body's patch is its whole difference from the base.
STAGE.json in OUT records the pin, the patches and their SHA-256, so two copies built from the
same STAGE.json are the same source. Never edits the repository itself.
"""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: {text.count(old)} matches for {old[:80]!r}")
    path.write_text(text.replace(old, new))


def main() -> None:
    pin, out, patches = sys.argv[1], Path(sys.argv[2]).resolve(), [Path(p).resolve() for p in sys.argv[3:]]
    root = Path(subprocess.check_output(["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True).strip())
    assert root not in out.parents and out != root, "a copy outside the repository"
    full = subprocess.check_output(["git", "-C", str(root), "rev-parse", pin + "^{commit}"], text=True).strip()
    out.mkdir(parents=True, exist_ok=False)
    tar = subprocess.run(["git", "archive", full, *INPUTS], cwd=root, check=True, stdout=subprocess.PIPE).stdout
    subprocess.run(["tar", "x", "-C", str(out)], input=tar, check=True)
    # Harness only, identical in every arm: build the rlib alone (the example links it; the
    # shipped cdylib would add a second fat-LTO link to every build and changes no example code).
    once(out / "Cargo.toml", 'crate-type = ["cdylib", "rlib"]', 'crate-type = ["rlib"]')
    src = out / "src"
    once(src / "lib.rs", "\npub fn decode_parallel(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {",
         """
/// Research hook (paid-inversion-climb harness): the direct whole-output route at exactly
/// `workers` workers, bypassing only the core-count admission; `None` where it refuses.
#[doc(hidden)]
pub fn pic_direct(data: &[u8], workers: usize) -> Option<Vec<u8>> {
    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT).map(|x| x.0)
}

pub fn decode_parallel(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {""")
    (out / "examples" / "pic_call.rs").write_text((HERE / "pic_call.rs").read_text())
    rec = {"pin": full, "patches": []}
    for p in patches:
        subprocess.run([sys.executable, str(p), str(out)], check=True)
        rec["patches"].append({"path": str(p), "sha256": hashlib.sha256(p.read_bytes()).hexdigest()})
    (out / "STAGE.json").write_text(json.dumps(rec, indent=1) + "\n")
    print(f"staged {full[:12]} with {len(patches)} patch(es) in {out}")


if __name__ == "__main__":
    main()
