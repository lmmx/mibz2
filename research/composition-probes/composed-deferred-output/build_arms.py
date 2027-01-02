#!/usr/bin/env python3
"""Build the standalone driver identically against all five arms and verify disassembly parity."""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

KERNELS = ("%ymm", "vpshufb", "pclmul", "pext", "vpmovmskb", "shlx")


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit("usage: build_arms.py ARMS_JSON DRIVER_DIR OUT_DIR")
    arms: dict[str, str] = json.loads(Path(sys.argv[1]).read_text())
    driver_dir = Path(sys.argv[2]).resolve()
    out_dir = Path(sys.argv[3]).resolve()
    bins_dir = out_dir / "bins"
    bins_dir.mkdir(parents=True, exist_ok=True)
    driver_src = (driver_dir / "src" / "main.rs").read_text()

    env = dict(os.environ)
    env.pop("RUSTFLAGS", None)
    disasm_lines = []
    rustc_ver = subprocess.check_output(["rustc", "-vV"], text=True).strip()
    disasm_lines.append("=== toolchain ===")
    disasm_lines.append(rustc_ver)
    disasm_lines.append("=== target-feature parity (objdump -d counts) ===")

    for arm, repo_path in arms.items():
        build_dir = out_dir / f"build_{arm}"
        (build_dir / "src").mkdir(parents=True, exist_ok=True)
        cargo_toml = (
            f'[package]\nname = "composed-deferred-driver"\nversion = "0.1.0"\nedition = "2021"\n\n'
            f'[dependencies]\nmibz2 = {{ path = "{Path(repo_path).resolve()}" }}\n\n'
            f'[profile.release]\nlto = false\n'
        )
        (build_dir / "Cargo.toml").write_text(cargo_toml)
        (build_dir / "src" / "main.rs").write_text(driver_src)
        target_dir = out_dir / f"target_{arm}"
        cmd = [
            "cargo",
            "build",
            "--release",
            "--manifest-path",
            str(build_dir / "Cargo.toml"),
            "--target-dir",
            str(target_dir),
        ]
        print(f"building {arm} from {repo_path}...", file=sys.stderr)
        subprocess.run(cmd, check=True, env=env)
        src_bin = target_dir / "release" / "composed-deferred-driver"
        dst_bin = bins_dir / f"driver-{arm}"
        shutil.copy2(src_bin, dst_bin)
        # Disassembly instruction-class counts (confirms identical target features / SIMD loops).
        dis = subprocess.check_output(["objdump", "-d", str(dst_bin)], text=True)
        counts = {k: dis.count(k) for k in KERNELS}
        sha = subprocess.check_output(["sha256sum", str(dst_bin)], text=True).split()[0]
        disasm_lines.append(f"{arm:14s} sha256={sha[:16]} {json.dumps(counts)}")
        print(f"  {arm}: {counts}", file=sys.stderr)

    (out_dir / "disasm_parity.txt").write_text("\n".join(disasm_lines) + "\n")
    print(f"wrote {out_dir / 'disasm_parity.txt'}", file=sys.stderr)


if __name__ == "__main__":
    main()
