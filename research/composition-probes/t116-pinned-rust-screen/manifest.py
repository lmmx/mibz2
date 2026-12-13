#!/usr/bin/env python3
"""Record reproducibility pins and recheck every input hash."""

import hashlib, json, subprocess
from run import ROOT, HERE, BASE, ENV, VG, exe


def sha(path):
    """Hash one immutable artifact."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def output(cmd):
    """Capture a tool version or host description."""
    return subprocess.check_output(list(map(str, cmd)), env=ENV, cwd=ROOT, text=True)


source = json.loads((ROOT / "bench/wikidata.json").read_text())
inputs = []
for w in source["windows"]:
    path = ROOT / source["windows_dir"] / (w["name"] + ".bin")
    assert path.stat().st_size == w["length"] and sha(path) == w["sha256"]
    inputs.append({"name": w["name"], "bytes": path.stat().st_size, "sha256": sha(path)})
result = {
    "source": BASE,
    "input_branch": "a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a",
    "inputs": inputs,
    "rustc": output(["rustc", "-vV"]),
    "cargo": output(["cargo", "-V"]),
    "valgrind": output([VG, "--version"]),
    "valgrind_deb_sha256": sha(ROOT / "target/t116-tools/valgrind.deb"),
    "valgrind_url": "https://deb.debian.org/debian/pool/main/v/valgrind/valgrind_3.24.0-3_amd64.deb",
    "uname": output(["uname", "-a"]),
    "lscpu": output(["lscpu"]),
    "libc": output(["ldd", "--version"]),
    "flags": {
        "profile": "release",
        "opt-level": 3,
        "lto": "fat",
        "codegen-units": 1,
        "debug": "line-tables-only",
        "features": "default",
        "RUSTFLAGS": None,
        "target_cpu": "default x86-64",
        "RUSTUP_TOOLCHAIN": "1.99.1",
    },
    "arms": {},
}
for a in ("k4", "k8", "k16"):
    d = ROOT / f"target/t116-screen/{a}"
    result["arms"][a] = {
        "profile_binary_sha256": sha(exe(a)),
        "verify_binary_sha256": sha(exe(a, "t116_verify")),
        "lane_source_sha256": sha(d / "src/open/lanes.rs"),
        "driver_sha256": sha(d / "examples/tie_driver.rs"),
        "verify_driver_sha256": sha(d / "examples/t116_verify.rs"),
    }
(HERE / "results/manifest.json").write_text(json.dumps(result, indent=2) + "\n")
print("toolchain, binaries and all 12 input hashes recorded")
