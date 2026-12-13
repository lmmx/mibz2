"""Build isolated stock & Flat+Tour overlay binaries in target/sparse-seed-hungry-entropy/."""

from __future__ import annotations

import hashlib
import importlib.util
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "sparse-seed-hungry-entropy"
BUILD = OUT / "build"
BIN = OUT / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
    "--cfg",
    'feature="pooled-division"',
]


def call(args: list[str]) -> None:
    """Run subprocess command and raise on failure."""
    print("+", " ".join(args), flush=True)
    subprocess.run(args, check=True)


def load_ft_patcher():
    """Import `patch_overlay` from the verified `flat-spelling-tour-factorial` probe."""
    ft_build = ROOT / "research" / "composition-probes" / "flat-spelling-tour-factorial" / "build.py"
    spec = importlib.util.spec_from_file_location("ft_build", ft_build)
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod.patch_overlay


def attach_sparse_module(src: Path) -> None:
    """Add `sparse_entropy.rs` as a public module inside the isolated scratch `src/`."""
    shutil.copy(HERE / "sparse_entropy.rs", src / "sparse_entropy.rs")
    lib_rs = src / "lib.rs"
    text = lib_rs.read_text(encoding="utf-8")
    if "pub mod sparse_entropy;" not in text:
        lib_rs.write_text(text + "\npub mod sparse_entropy;\n", encoding="utf-8")


def build_one(name: str, src: Path, extra_flags: list[str]) -> Path:
    """Compile rlib + thin-LTO driver binary."""
    out_dir = BUILD / name
    out_dir.mkdir(parents=True, exist_ok=True)
    rlib = out_dir / "libmibz2.rlib"
    call(
        [
            "rustc",
            "--crate-name",
            "mibz2",
            "--crate-type",
            "rlib",
            *COMMON_FLAGS,
            *extra_flags,
            str(src / "lib.rs"),
            "-o",
            str(rlib),
        ]
    )
    exe = BIN / name
    call(
        [
            "rustc",
            "--crate-name",
            f"driver_{name}",
            "--edition=2021",
            "-Copt-level=3",
            "-Clto=thin",
            "-Cdebuginfo=line-tables-only",
            *extra_flags,
            "--extern",
            f"mibz2={rlib}",
            str(HERE / "driver.rs"),
            "-o",
            str(exe),
        ]
    )
    return exe


def sha256(p: Path) -> str:
    """Return hex SHA-256 of file `p`."""
    return hashlib.sha256(p.read_bytes()).hexdigest()


def main() -> None:
    """Build stock and/or Flat+Tour overlay drivers without touching repository `src/`."""
    import sys

    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    BUILD.mkdir(parents=True, exist_ok=True)
    BIN.mkdir(parents=True, exist_ok=True)
    built = []

    if which in ("all", "stock"):
        stock_src = BUILD / "stock_src"
        if stock_src.exists():
            shutil.rmtree(stock_src)
        shutil.copytree(ROOT / "src", stock_src)
        attach_sparse_module(stock_src)
        built.append(build_one("stock", stock_src, []))

    if which in ("all", "overlay"):
        patch_overlay = load_ft_patcher()
        ov_src = BUILD / "overlay_src"
        if ov_src.exists():
            shutil.rmtree(ov_src)
        shutil.copytree(ROOT / "src", ov_src)
        patch_overlay(ov_src, diag=False)
        lib_rs = ov_src / "lib.rs"
        lib_txt = lib_rs.read_text(encoding="utf-8")
        lib_txt = lib_txt.replace("mod open;", "pub mod open;", 1)
        lib_rs.write_text(lib_txt, encoding="utf-8")
        attach_sparse_module(ov_src)
        built.append(build_one("overlay", ov_src, ["--cfg", "overlay"]))

    for p in built:
        print(f"BUILT {p.name:10s} {p.stat().st_size:>10d} B  sha256={sha256(p)[:16]}")


if __name__ == "__main__":
    main()
