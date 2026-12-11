"""Rebuild the unpatched shipped K=4 Open decoder from its pinned Git objects."""

import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import tarfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
JOURNAL = ROOT / "docs/journal/2026-12-08-routing-and-spelling"
SCREEN = json.loads((HERE / "screen.json").read_text())
TOOLCHAIN = "1.99.1-x86_64-unknown-linux-gnu"


def sha(path):
    with Path(path).open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def output(*args, **kwargs):
    return subprocess.check_output(list(args), **kwargs)


def source_files(directory):
    """Recover each Wikidata window at its pinned content hash, using the local cache first."""
    paths = []
    for entry in SCREEN["inputs"]:
        name = "windows/wikidata-20261019/" + entry["name"] + ".bin"
        p = ROOT / name
        if not p.exists():
            p = Path(directory) / Path(name).name
            p.write_bytes(output("git", "show", SCREEN["input_branch"] + ":" + name))
        if sha(p) != entry["sha256"]:
            raise ValueError(f"wrong input {p}")
        paths.append(p)
    return paths


def clean_build_env():
    env = dict(os.environ, RUSTUP_TOOLCHAIN=TOOLCHAIN, LC_ALL="C")
    for key in list(env):
        if key in {
            "FORCED",
            "RUSTFLAGS",
            "RUSTC",
            "RUSTC_WRAPPER",
            "RUSTC_WORKSPACE_WRAPPER",
            "CARGO_ENCODED_RUSTFLAGS",
            "CARGO_TARGET_DIR",
            "CARGO_BUILD_TARGET_DIR",
        } or key.startswith(("CARGO_PROFILE_", "CARGO_TARGET_", "CARGO_BUILD_")):
            del env[key]
    return env


def build_k4(scratch, files, out):
    """Build unpatched K=4 tie_driver and t116_verify and verify Plain/CRC parity."""
    arm = SCREEN["arm"]
    dest = Path(scratch) / "k4"
    dest.mkdir()
    source = SCREEN["source"]
    archive = output(
        "git",
        "archive",
        source,
        "Cargo.toml",
        "Cargo.lock",
        "README.md",
        "src",
        "examples",
        "tests",
        "benches",
    )
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        tar.extractall(dest, filter="data")

    driver = dest / "examples/tie_driver.rs"
    driver.write_bytes((JOURNAL / "endpoint_tie_replace/tie_driver.rs").read_bytes())
    verifier = dest / "examples/t116_verify.rs"
    verifier.write_bytes(
        (
            ROOT
            / "research/permutation-constructor-probes/endpoint-packed-tie/"
            / "endpoint_direct_tie.rs"
        ).read_bytes()
    )
    for path, key in [
        (driver, "driver"),
        (verifier, "verify_driver"),
        (dest / "src/open/lanes.rs", "lane_source"),
    ]:
        if sha(path) != arm[key + "_sha256"]:
            raise ValueError(f"wrong {key} for K=4")

    env = clean_build_env()
    for args, key in [(("rustc", "-vV"), "rustc"), (("cargo", "-V"), "cargo")]:
        if output(*args, cwd=dest, env=env, text=True) != SCREEN[key]:
            raise ValueError(f"wrong {key}")

    with (Path(out) / "build-4.log").open("w") as log:
        subprocess.run(
            [
                "cargo",
                "build",
                "--locked",
                "--release",
                "--target-dir",
                "target",
                "--example",
                "tie_driver",
                "--example",
                "t116_verify",
                "-vv",
            ],
            check=True,
            cwd=dest,
            env=env,
            stdout=log,
            stderr=subprocess.STDOUT,
        )

    binaries = dest / "target/release/examples"
    verify = output(
        binaries / "t116_verify",
        "1",
        *files,
        env=dict(env, VERIFY_PLAIN="1"),
        stderr=subprocess.STDOUT,
        text=True,
    )
    (Path(out) / "parity-4.txt").write_text(verify)
    expected_plain = (
        f"verified {SCREEN['expected_blocks']} blocks {SCREEN['parity_bytes']} bytes "
        f"against Plain; FNV1a {SCREEN['parity_fnv1a']}"
    )
    expected_fold = (
        f"blocks {SCREEN['expected_blocks']} bytes {SCREEN['parity_bytes']} "
        f"fold {SCREEN['parity_fold']}"
    )
    if expected_plain not in verify or expected_fold not in verify:
        raise ValueError("failed Plain/CRC parity for K=4")

    binary = binaries / "tie_driver"
    identity = {"sha256": sha(binary), "elf": output("readelf", "-n", binary, text=True)}
    (Path(out) / "binary-4.json").write_text(json.dumps(identity, indent=2, sort_keys=True) + "\n")
    return binary
