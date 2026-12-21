"""Build, disassemble and bind the exact six on-disk clocks to the checkout."""
from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path[:0] = [str(HERE.parent), str(ROOT / "bench")]
import codegen  # noqa: E402
import coop_measure  # noqa: E402
import screen  # noqa: E402

RECIPE = "bench-post-mtf-dispatch-i9"
PLAN = ROOT / f"bench/cooperative/{RECIPE}.json"
V5 = HERE.parent.parent / "factorial-stack-composition/v5/clock.rs"
TARGET = ROOT / "target/post-mtf-i9"
DRIVER = str((HERE / "ab.py").relative_to(ROOT))
CHILD = str((HERE / "child.sh").relative_to(ROOT))
AB = ROOT / "target/release/examples/ab"
TOOLCHAIN = "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
ARMS = [f"{b}_{arm}" for b in "dj" for arm in ("base", "star", "route")]
LAYOUT = dict(d="default", j="jcc32")
FEATURE = "post-mtf-dispatch"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def specification(arm):
    require(arm in ARMS, f"unregistered arm {arm}")
    build, strategy = arm.split("_")
    flags = "M" if strategy == "base" else "RBSM"
    features = screen.COMMON.copy()
    features += [screen.FLAGS[x] for x in flags if x != "M"]
    if strategy == "route":
        features.append(FEATURE)
    return LAYOUT[build], features, flags


def head():
    return subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()


def validate_sources(plan):
    for group in (plan["sources"], plan["measure"]["builds"]):
        for key, digest in group.items():
            require(screen.sha(ROOT / key) == digest, f"changed source: {key}")


def audit(arm, path):
    layout, features, flags = specification(arm)
    result = codegen.asm_check.check_binary(path, layout, set(flags), True)
    require(result["ok"], (arm, result["errors"]))
    text = codegen.asm_check.disasm(path)
    bodies = {}
    for name in ("find_blocks_avx2_stride2", "front_avx2_u8", "fill_avx2_trusted",
                 "room_segments::<32, 1, true>", "mibz2::crc::clmul_update",
                 "spell_inline_long_avx2", "PageSettlement<true>"):
        present, body = codegen.asm_check.extract_fn(text, name)
        require(present, f"{arm} missing {name}")
        bodies[name] = hashlib.sha256(body.encode()).hexdigest()[:16]
    for name in ("dispatch::try_sparse", "dispatch::Routing>::refused"):
        present, body = codegen.asm_check.extract_fn(text, name)
        require(present == arm.endswith("_route"), f"{arm} {name} presence={present}")
        if present:
            bodies[name] = hashlib.sha256(body.encode()).hexdigest()[:16]
    # The checker rejects either B symbol in the base arm, but does not
    # emit that negative marker. Archive the verified absence as well.
    if "B" not in flags:
        result["details"]["sym:eliminate_narrow_bm8_avx2"] = "absent (want absent)"
    return dict(sha256=screen.sha(path), features=features, layout=layout,
                rustflags=screen.BUILDS[layout], flags=result["flags"], details=result["details"],
                function_disassembly_sha256_16=bodies)


def compile_clocks(pin):
    target = TARGET / pin
    target.mkdir(parents=True, exist_ok=True)
    # This is the original v5 clock verbatim, including the digest on the
    # warm decode and byte count, endpoints, block count and fallback checks.
    with tempfile.TemporaryDirectory(dir=target) as temp:
        src = Path(temp)
        with subprocess.Popen(["git", "archive", pin, "Cargo.toml", "Cargo.lock", "README.md",
                               "rust-toolchain.toml", "src", "examples", "tests", "benches"],
                              cwd=ROOT, stdout=subprocess.PIPE) as git:
            subprocess.run(["tar", "-x", "-C", src], stdin=git.stdout, check=True)
            require(git.wait() == 0, "archive failed")
        (src / "src/bin").mkdir(exist_ok=True)
        shutil.copyfile(V5, src / "src/bin/factorial_v5_clock.rs")
        receipts = {}
        for arm in ARMS:
            build, features, _ = specification(arm)
            env = {**os.environ, "RUSTFLAGS": screen.BUILDS[build]}
            for key in ("CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR", "CARGO_ENCODED_RUSTFLAGS"):
                env.pop(key, None)
            td = target / build
            subprocess.run(["cargo", "build", "--release", "--locked", "--quiet",
                            "--target-dir", td, "--bin", "factorial_v5_clock",
                            "--features", ",".join(features)], cwd=src, env=env, check=True,
                           stdout=sys.stderr)
            path = TARGET / arm
            shutil.copy2(td / "release/factorial_v5_clock", path)
            receipts[arm] = audit(arm, path)
    return receipts


def validate_executables(pin, acts):
    require(acts["pin"] == pin and acts["rustc"] == TOOLCHAIN, "stale build")
    require(acts["ab"] == screen.sha(AB), "changed ab binary")
    require(sorted(acts["arms"]) == sorted(ARMS), "missing clock")
    for arm in ARMS:
        require(acts["arms"][arm]["sha256"] == screen.sha(TARGET / arm), f"changed {arm}")


def prepared():
    record = json.loads((TARGET / "audit.json").read_text())
    validate_executables(head(), record)
    return record


def prepare():
    plan = json.loads(PLAN.read_text())
    validate_sources(plan)
    compiler = subprocess.check_output(["rustc", "-V"], text=True).strip()
    require(compiler == TOOLCHAIN, compiler)
    # Same artifact-identity check as a stock cooperative prepare. It runs
    # here so we can include the disassembly receipt in the machine facts.
    coop_measure.prepare_batch({"measure": {"ab": str(AB), "prepare": plan["prepare_ab"]}})
    pin = head()
    tree = subprocess.check_output(["git", "rev-parse", pin + ":src"], text=True).strip()
    require(tree == plan["source_tree"], "source does not match registered candidate")
    manifest = TARGET / "audit.json"
    if manifest.exists() and json.loads(manifest.read_text())["pin"] == pin:
        return prepared()
    record = dict(pin=pin, rustc=compiler, ab=screen.sha(AB), arms=compile_clocks(pin))
    validate_executables(pin, record)
    (TARGET / "clock-ticks").write_text(str(os.sysconf("SC_CLK_TCK")) + "\n")
    manifest.with_suffix(".tmp").write_text(json.dumps(record, sort_keys=True, indent=2) + "\n")
    manifest.with_suffix(".tmp").replace(manifest)
    return record


if __name__ == "__main__":
    require(len(sys.argv) == 2 and sys.argv[1] in ARMS, "expected one registered clock")
    # ab calls this once per arm before a run, outside every child.
    record = json.loads((TARGET / "audit.json").read_text())
    arm = sys.argv[1]
    require(record["pin"] == head(), "wrong clock pin")
    require(record["arms"][arm]["sha256"] == screen.sha(TARGET / arm), "changed clock")
    print("ab validate/1 parallel")
