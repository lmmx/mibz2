#!/usr/bin/env python3
"""Stage solo_first_hol.rs onto a clean git archive copy of origin/master (bfa29cfd1) for parity testing."""
import argparse
import io
import shutil
import subprocess
import tarfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("dest", type=Path)
    ap.add_argument("--rev", default="bfa29cfd1ed54bc47b1376b6f72c2fbd9b8522b0")
    args = ap.parse_args()

    dest: Path = args.dest
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)

    tar_bytes = subprocess.check_output(["git", "-C", str(REPO), "archive", args.rev])
    with tarfile.open(fileobj=io.BytesIO(tar_bytes), mode="r:") as tf:
        tf.extractall(dest)

    # Declare solo_first_hol submodule inside src/placed/contiguous.rs (research-only, staged copy).
    ctg_rs = dest / "src/placed/contiguous.rs"
    with ctg_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub mod solo_first_hol;\n")

    shutil.copy2(HERE / "solo_first_hol.rs", dest / "src/placed/contiguous/solo_first_hol.rs")

    lib_rs = dest / "src/lib.rs"
    with lib_rs.open("a") as f:
        f.write("\n#[doc(hidden)]\npub use placed::contiguous::solo_first_hol;\n")

    shutil.copy2(HERE / "verify_driver.rs", dest / "examples/verify_solo_first_hol.rs")
    print(f"staged solo_first_hol into {dest} from {args.rev}")


if __name__ == "__main__":
    main()
