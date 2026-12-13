"""Build every arm of `pshl-flat-tour-i9` from one `src/` with one driver and one codegen.

Each arm copies the repository's `src/` to `target/pshl-flat-tour/<arm>/src`, applies the
owning campaign's own, unchanged overlay patcher (imported from its probe directory), appends
one `pshl_arm_configure` shim to the scratch `lib.rs` selecting that campaign's arm, and links
`driver.rs` against it. The stock arm `S` gets only the no-op shim, so it is the shipped
decoder's whole-block pool (PSHL on today's `src/`). Every arm uses the same flags: baseline
x86-64 codegen (no `target-cpu`), `opt-level=3`, one codegen unit, fat LTO on the driver,
`pooled-division` on. Nothing under the repository's `src/` changes.

    python3 build.py [ARM ...]       # all arms by default; prints one BUILT line per arm
"""

import hashlib
import importlib.util
import os
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PROBES = HERE.parent
ROOT = HERE.parents[2]
OUT = ROOT / "target" / "pshl-flat-tour"
FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-A",
    "dead_code",
    "--cfg",
    'feature="pooled-division"',
]

# arm: (campaign probe directory, patcher, patcher argument, extra cfgs, shim body)
# The shim body runs once in `pshl_arm_configure`, inside the scratch crate's root.
ARMS = {
    "S": (None, None, None, [], ""),
    "FT": (
        "out-tail-packed-tour-inline-flat",
        "patch_overlay",
        False,
        ["overlay"],
        "probe_configure(INDUCE_REF_FLAT, WALK_REF_VEC);",
    ),
    "OSF": (
        "out-tail-packed-tour-inline-flat",
        "patch_overlay",
        False,
        ["overlay"],
        "probe_configure(INDUCE_OUT_SCRATCH_FLAT, WALK_OUT_U16_V2);",
    ),
    "IFPT": (
        "fused-l1-tour-rle1-crc-inline3-flat",
        "patch_overlay",
        False,
        ["overlay"],
        "probe_configure(MODE_IF_PT);",
    ),
    "SLF": (
        "action-collective-regen-tour",
        "patch_overlay",
        False,
        ["overlay"],
        "acrt_configure(2);",
    ),
    "CFPT": (
        "bounded-epoch-tour-compact-flat",
        "patch_overlay",
        False,
        ["overlay", "flat_compact", "tour_paged16_shared"],
        "",
    ),
    "CF": (
        "affix-flat-direct-chunk-nostitch",
        "patch_affix_and_ds",
        "cf",
        [],
        "",
    ),
    "G32": (
        "side1-covering-guarded-pool",
        "patch_overlay",
        None,
        [],
        "open::side1_control::configure(5, true);",
    ),
}
BUILDERS = {"side1-covering-guarded-pool": "build_track2.py"}


def call(args):
    """Run a command, echoing it, and raise on failure."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def campaign(probe):
    """The campaign's own build module, imported from its directory (never modified)."""
    path = PROBES / probe / BUILDERS.get(probe, "build.py")
    spec = importlib.util.spec_from_file_location(f"campaign_{probe.replace('-', '_')}", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def sha256(p):
    """Lowercase hex SHA-256 of a file."""
    return hashlib.sha256(Path(p).read_bytes()).hexdigest()


def build(arm):
    """Build one arm's scratch crate and its driver; return the driver's path."""
    probe, patcher, arg, cfgs, shim = ARMS[arm]
    work = OUT / arm
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    src = work / "src"
    shutil.copytree(ROOT / "src", src)
    if probe:
        mod = campaign(probe)
        fn = getattr(mod, patcher)
        if patcher == "patch_affix_and_ds":
            fn(src, mod.ARMS[arg])
        elif arg is None:
            fn(src)
        else:
            fn(src, arg)
    with (src / "lib.rs").open("a", encoding="utf-8") as f:
        f.write(f"\n#[doc(hidden)]\npub fn pshl_arm_configure() {{\n    {shim}\n}}\n")
    cfg = [x for c in cfgs for x in ("--cfg", c)]
    lib = work / "libmibz2.rlib"
    call(
        [
            "rustc",
            *FLAGS,
            *cfg,
            "--crate-type=rlib",
            "--crate-name=mibz2",
            src / "lib.rs",
            "-o",
            lib,
        ]
    )
    exe = OUT / "bin" / arm
    exe.parent.mkdir(parents=True, exist_ok=True)
    call(
        [
            "rustc",
            *FLAGS,
            "-Clto=fat",
            *cfg,
            "--extern",
            f"mibz2={lib}",
            HERE / "driver.rs",
            "-o",
            exe,
        ]
    )
    print(f"BUILT {arm} {sha256(exe)}", flush=True)
    return exe


def main():
    """Command-line entry point."""
    for k in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
        if os.environ.get(k):
            raise SystemExit(f"{k} must be unset (baseline codegen)")
    arms = sys.argv[1:] or list(ARMS)
    for arm in arms:
        build(arm)


if __name__ == "__main__":
    main()
