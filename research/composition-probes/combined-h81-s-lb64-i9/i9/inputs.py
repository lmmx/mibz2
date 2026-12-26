"""Build and SHA-256-verify each matched AOT arm from immutable master a60552ac."""
import hashlib, os, shutil, subprocess, sys
from pathlib import Path

BASE = "a60552acc7deef25c68515f50932acc87cb3634f"
AOT = "-C target-feature=+avx2,+pclmulqdq,+sse4.1,+ssse3"
JCC = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"

PATCHES = {
    "stock-aot-D": ("safe-arch-lock.patch", "c6d761cd4c7bdfc94ac02429a02ff286e8354204dce2b16e5c37e580ad8dd928", AOT),
    "stock-aot-J": ("safe-arch-lock.patch", "c6d761cd4c7bdfc94ac02429a02ff286e8354204dce2b16e5c37e580ad8dd928", f"{AOT} {JCC}"),
    "h81-aot-D":   ("h81-4027-aot.patch",   "3552f19c892d143e9e6d44dc61cd651b919d1c08d54f01a24c85f89f048b91ea", AOT),
    "h81-aot-J":   ("h81-4027-aot.patch",   "3552f19c892d143e9e6d44dc61cd651b919d1c08d54f01a24c85f89f048b91ea", f"{AOT} {JCC}"),
    "comb-aot-D":  ("combined-h81-lb64.patch", "652afb51e341d747851f50002f8a08e17c93658d4a049f17afdb0b131e0eed89", AOT),
    "comb-aot-J":  ("combined-h81-lb64.patch", "652afb51e341d747851f50002f8a08e17c93658d4a049f17afdb0b131e0eed89", f"{AOT} {JCC}"),
    "comb-aot-J":  ("combined-h81-lb64.patch", "652afb51e341d7478515f50932acc87cb3634f", f"{AOT} {JCC}"),
}

def main():
    arm, work_s = sys.argv[1], sys.argv[2]
    here = Path(__file__).resolve().parent
    root = here.parents[3]
    patch_name, want_sha, rustflags = PATCHES[arm]
    patch_path = here.parent / "patches" / patch_name
    got_sha = hashlib.sha256(patch_path.read_bytes()).hexdigest()
    assert got_sha == want_sha, f"patch digest mismatch for {patch_name}: {got_sha} != {want_sha}"

    work = Path(work_s)
    src = work / "src"
    tdir = work / "build"
    if not (tdir / "release/examples/ab").exists():
        if src.exists():
            shutil.rmtree(src)
        src.mkdir(parents=True)
        p = subprocess.Popen(["git", "archive", BASE], cwd=root, stdout=subprocess.PIPE)
        subprocess.run(["tar", "-xC", str(src)], stdin=p.stdout, check=True)
        p.wait()
        assert p.returncode == 0
        subprocess.run(["git", "apply", str(patch_path)], cwd=src, check=True)
        env = os.environ.copy()
        env["RUSTFLAGS"] = rustflags
        env["CARGO_TARGET_DIR"] = str(tdir)
        subprocess.run(["cargo", "build", "--release", "--locked", "--example", "ab"], cwd=src, env=env, check=True)

if __name__ == "__main__":
    main()
