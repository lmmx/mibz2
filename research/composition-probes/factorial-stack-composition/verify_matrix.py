#!/usr/bin/env python3
"""Build all 16 Resolution-IV factorial arms x 2 builds (default, jcc32) = 32 binaries
from the current HEAD (via clean git archive in target/factorial-verify/), verify:
  - exact SHA-256, bytes, blocks, fallback=false on all 6 corpora + onebyte at 1T & 10T
  - exact malformed-input parity across every *.bz2 malformed fixture at 1T & 10T
  - Standing Rule #3820 machine-code parity via asm_check.py on all 32 binaries
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).resolve().parent
WORK = ROOT / "target" / "factorial-verify"
RUNNER_SRC = ROOT / "research" / "retained-rank-stack" / "runner.rs"
CORPUS = ROOT / "corpora" / "wikidata.bz2"
TEXT = ROOT / "research" / "composition-probes" / "a6b-aos6fp-ship-i9" / "corpora" / "text.bz2"
RUNS = ROOT / "research" / "composition-probes" / "a6b-aos6fp-ship-i9" / "corpora" / "runs.bz2"
PATTERN = ROOT / "research" / "composition-probes" / "a6b-aos6fp-ship-i9" / "corpora" / "pattern.bz2"
RECORDS = ROOT / "research" / "pooled-division" / "corpora" / "records.bz2"
RANDOM_C = ROOT / "research" / "pooled-division" / "corpora" / "random.bz2"
ONEBYTE = ROOT / "research" / "composition-probes" / "middle-workers-open" / "onebyte.bz2"
MALFORMED_DIR = ROOT / "research" / "composition-probes" / "fused-adaptive-open-stack" / "data" / "malformed"
ALIGN = "-C llvm-args=-x86-branches-within-32B-boundaries"

FLAG_TO_FEATURE = {
    "R": "retained-ranks",
    "B": "atlas-elim-bm8",
    "F": "atlas-fused-seal-wire",
    "S": "atlas-settle-v6",
    "X": "spell-xmm8",
    "P": "elim-pair33",
    "M": "atlas-magic-avx2",
}


def design_16(include_h2: bool) -> list[tuple[str, list[str]]]:
    """Return 16 Resolution-IV fractional factorial runs in Yates order.

    7-factor 2^(7-3)_IV (when H2/S admitted):
      Base: 1=R, 2=B, 3=F, 4=S
      Generators: 5=X=1*2*3, 6=P=2*3*4, 7=M=1*3*4
    6-factor 2^(6-2)_IV (when H2/S excluded):
      Base: 1=R, 2=B, 3=F, 4=P
      Generators: 5=X=1*2*3, 6=M=2*3*4
    """
    arms: list[tuple[str, list[str]]] = []
    for idx in range(16):
        b1 = -1 if ((idx >> 0) & 1) == 0 else 1
        b2 = -1 if ((idx >> 1) & 1) == 0 else 1
        b3 = -1 if ((idx >> 2) & 1) == 0 else 1
        b4 = -1 if ((idx >> 3) & 1) == 0 else 1
        if include_h2:
            # Flip signs so idx=0 is ALL-OFF and idx=15 is ALL-ON:
            # With I = 1235 = 2346 = 1347, (+,+,+,+) gives (+,+,+,+,+,+,+) and (-,-,-,-) gives (-,-,-,-,-,-,-).
            vals = {
                "R": b1,
                "B": b2,
                "F": b3,
                "S": b4,
                "X": b1 * b2 * b3,
                "P": b2 * b3 * b4,
                "M": b1 * b3 * b4,
            }
            order = ["R", "B", "F", "S", "X", "P", "M"]
        else:
            vals = {
                "R": b1,
                "B": b2,
                "F": b3,
                "P": b4,
                "X": b1 * b2 * b3,
                "M": b2 * b3 * b4,
            }
            order = ["R", "B", "F", "P", "X", "M"]
        on = [k for k in order if vals[k] == 1]
        name = f"arm{idx:02d}_" + ("".join(on) if on else "BASE")
        arms.append((name, on))
    return arms


def stage_tree(dest: Path) -> None:
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    p1 = subprocess.Popen(
        ["git", "archive", "HEAD", "Cargo.toml", "Cargo.lock", "README.md", "rust-toolchain.toml", "src", "benches", "tests", "examples"],
        cwd=str(ROOT),
        stdout=subprocess.PIPE,
    )
    p2 = subprocess.Popen(["tar", "-x", "-C", str(dest)], stdin=p1.stdout)
    assert p1.stdout is not None
    p1.stdout.close()
    assert p2.wait() == 0 and p1.wait() == 0
    (dest / "src" / "bin").mkdir(parents=True, exist_ok=True)
    shutil.copy2(RUNNER_SRC, dest / "src" / "bin" / "factorial_runner.rs")


def build_and_verify_one(
    tree: Path,
    arm_idx: int,
    name: str,
    flags: list[str],
    build: str,
    include_h2: bool,
    corpora: list[tuple[str, Path]],
    malformed: list[Path],
    ref_out: dict[str, str],
    worker_id: int = 0,
) -> dict:
    feats = ["par-fused", "worker-kernel-stack"] + [FLAG_TO_FEATURE[f] for f in flags]
    tdir = WORK / f"target-w{worker_id}-{build}"
    env = os.environ.copy()
    env["RUSTUP_TOOLCHAIN"] = "1.99.1"
    if build == "jcc32":
        env["RUSTFLAGS"] = ALIGN
    else:
        env.pop("RUSTFLAGS", None)

    subprocess.run(
        ["cargo", "build", "--quiet", "--release", "--locked", "--target-dir", str(tdir),
         "--features", ",".join(feats), "--bin", "factorial_runner"],
        cwd=str(tree),
        env=env,
        check=True,
    )
    bin_dir = WORK / "bins"
    bin_dir.mkdir(parents=True, exist_ok=True)
    dst = bin_dir / f"{build}_{name}"
    shutil.copy2(tdir / "release" / "factorial_runner", dst)

    # Exactness & malformed parity
    checks_ok = 0
    for cname, cpath in corpora:
        for t in (1, 10):
            key = f"{cname}:{t}t"
            out = subprocess.check_output([str(dst), "--check", str(t), str(cpath)], text=True).strip()
            if out != ref_out[key]:
                raise RuntimeError(f"EXACTNESS MISMATCH {build}/{name} {key}: got [{out}] want [{ref_out[key]}]")
            checks_ok += 1
    for mf in malformed:
        for t in (1, 10):
            key = f"mal:{mf.name}:{t}t"
            out = subprocess.check_output([str(dst), "--malformed", str(t), str(mf)], text=True).strip()
            if out != ref_out[key]:
                raise RuntimeError(f"MALFORMED MISMATCH {build}/{name} {key}: got [{out}] want [{ref_out[key]}]")
            checks_ok += 1

    # #3820 asm check
    asm_cmd = [sys.executable, str(HERE / "asm_check.py"), str(dst), build, ",".join(flags)]
    if include_h2:
        asm_cmd.append("--require-h2")
    p_asm = subprocess.run(asm_cmd, text=True, capture_output=True)
    asm_res = json.loads(p_asm.stdout)
    if p_asm.returncode != 0 or not asm_res.get("ok"):
        raise RuntimeError(f"ASM CHECK FAILED {build}/{name}: {asm_res.get('errors')}")

    return {
        "arm_idx": arm_idx,
        "name": name,
        "build": build,
        "flags": flags,
        "features": ",".join(feats),
        "checks_ok": checks_ok,
        "asm_ok": True,
        "align_nops": asm_res["details"]["align_nops"],
        "avx512_regs": asm_res["details"]["avx512_regs"],
    }


def main() -> int:
    include_h2 = "--include-h2" in sys.argv
    if "--auto-h2" in sys.argv:
        summary = json.loads((HERE / "kernel_gate" / "results" / "kernel_gate_summary.json").read_text())
        h2_d = summary["H2"]["default"]["paired_median_ratio"]
        h2_j = summary["H2"]["jcc32"]["paired_median_ratio"]
        include_h2 = (min(h2_d, h2_j) < 1.0) and (max(h2_d, h2_j) <= 1.005)
    print(f"Factorial design: {'7-factor 2^(7-3)_IV (with H2/S)' if include_h2 else '6-factor 2^(6-2)_IV (without H2/S)'}")

    arms = design_16(include_h2)
    WORK.mkdir(parents=True, exist_ok=True)
    tree = WORK / "src"
    stage_tree(tree)

    corpora = [
        ("wikidata", CORPUS),
        ("text", TEXT),
        ("runs", RUNS),
        ("pattern", PATTERN),
        ("records", RECORDS),
        ("random", RANDOM_C),
        ("onebyte", ONEBYTE),
    ]
    for cname, cpath in corpora:
        assert cpath.exists(), f"missing corpus {cname}: {cpath}"
    malformed = sorted(MALFORMED_DIR.glob("*.bz2"))
    assert malformed, f"no malformed corpora in {MALFORMED_DIR}"

    # Reference outputs from arm00_BASE (default build)
    tdir = WORK / "target-w0-default"
    env = os.environ.copy()
    env["RUSTUP_TOOLCHAIN"] = "1.99.1"
    env.pop("RUSTFLAGS", None)
    subprocess.run(
        ["cargo", "build", "--quiet", "--release", "--locked", "--target-dir", str(tdir),
         "--features", "par-fused,worker-kernel-stack", "--bin", "factorial_runner"],
        cwd=str(tree),
        env=env,
        check=True,
    )
    ref_bin = WORK / "bins" / "ref_default_base"
    ref_bin.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(tdir / "release" / "factorial_runner", ref_bin)
    ref_out: dict[str, str] = {}
    for cname, cpath in corpora:
        for t in (1, 10):
            ref_out[f"{cname}:{t}t"] = subprocess.check_output(
                [str(ref_bin), "--check", str(t), str(cpath)], text=True
            ).strip()
    for mf in malformed:
        for t in (1, 10):
            ref_out[f"mal:{mf.name}:{t}t"] = subprocess.check_output(
                [str(ref_bin), "--malformed", str(t), str(mf)], text=True
            ).strip()

    # Parallelize 4 shards (each owns one target dir per build, zero lock contention).
    shards: list[list[tuple[str, int, str, list[str]]]] = [[] for _ in range(4)]
    k = 0
    for build in ("default", "jcc32"):
        for idx, (name, flags) in enumerate(arms):
            shards[k % 4].append((build, idx, name, flags))
            k += 1

    def run_shard(wid: int, items: list[tuple[str, int, str, list[str]]]) -> list[dict]:
        out = []
        for build, idx, name, flags in items:
            res = build_and_verify_one(tree, idx, name, flags, build, include_h2, corpora, malformed, ref_out, worker_id=wid)
            print(f"PASS [w{wid}] {build:7s} {name:16s} checks={res['checks_ok']} align_nops={res['align_nops']}", flush=True)
            out.append(res)
        return out

    results = []
    with ThreadPoolExecutor(max_workers=4) as ex:
        futs = [ex.submit(run_shard, wid, shards[wid]) for wid in range(4)]
        for f in as_completed(futs):
            results.extend(f.result())
    results.sort(key=lambda r: (r["build"], r["arm_idx"]))

    out_path = HERE / "matrix_verification.json"
    out_path.write_text(json.dumps({
        "include_h2": include_h2,
        "arms": arms,
        "results": results,
    }, indent=2) + "\n")
    print(f"ALL {len(results)}/32 PASS -> {out_path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
