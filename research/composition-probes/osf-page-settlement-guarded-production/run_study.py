#!/usr/bin/env python3
"""Build, verify (Gate 0), profile (Callgrind), and run dual-build paired VM benchmarks for the
2x2 factorial (`stock`, `settle`, `selfdesc`, `composed`) of guarded OSF page settlement and
`SelfDesc16` direct-page `movups` spelling.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import os
import random
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
STAGE_PY = HERE / "stage.py"
ARMS = ("stock", "settle", "selfdesc", "composed")
BUILDS = {
    "default": {},
    "jcc32": {"RUSTFLAGS": "-C llvm-args=-x86-branches-within-32B-boundaries"},
}

CORPORA_DIR = ROOT / "target/corpora"
BINS_DIR = ROOT / "target/osf-settled-bins"
RESULTS_DIR = HERE / "results"

# Critical values for 95% two-sided Student-t CI by degrees of freedom (df = n - 1).
T_CRIT = {
    1: 12.7062, 2: 4.3027, 3: 3.1824, 4: 2.7764, 5: 2.5706,
    6: 2.4469, 7: 2.3646, 8: 2.3060, 9: 2.2622, 10: 2.2281,
    11: 2.2010, 12: 2.1788, 13: 2.1604, 14: 2.1448, 15: 2.1314,
    16: 2.1199, 17: 2.1098, 18: 2.1009, 19: 2.0930, 20: 2.0860,
}


def sha256_file(p: Path) -> str:
    h = hashlib.sha256()
    with p.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def geo_ci(ratios: list[float]) -> tuple[float, float, float]:
    n = len(ratios)
    logs = [math.log(r) for r in ratios]
    mean = sum(logs) / n
    if n < 2:
        val = math.exp(mean)
        return (val, val, val)
    sd = math.sqrt(sum((x - mean) ** 2 for x in logs) / (n - 1))
    t = T_CRIT.get(n - 1, 1.96)
    half = t * sd / math.sqrt(n)
    return (math.exp(mean), math.exp(mean - half), math.exp(mean + half))


def build_arms(builds: list[str], arms: list[str]) -> None:
    for arm in arms:
        stage_dir = ROOT / "target/osf-settled-stage" / arm
        subprocess.run(
            [sys.executable, str(STAGE_PY), str(stage_dir), arm, "--local"],
            check=True,
            cwd=ROOT,
        )
    for bname in builds:
        out_dir = BINS_DIR / bname
        out_dir.mkdir(parents=True, exist_ok=True)
        tdir = ROOT / "target/osf-settled-release" / bname
        env = os.environ.copy()
        env["RUSTUP_AUTO_INSTALL"] = "0"
        env.pop("RUSTFLAGS", None)
        env.update(BUILDS[bname])
        for arm in arms:
            stage_dir = ROOT / "target/osf-settled-stage" / arm
            print(f"[build] {bname}/{arm} ...", flush=True)
            subprocess.run(
                [
                    "cargo",
                    "build",
                    "--release",
                    "--locked",
                    "--example",
                    "ab",
                    "--manifest-path",
                    str(stage_dir / "Cargo.toml"),
                    "--target-dir",
                    str(tdir),
                ],
                check=True,
                cwd=ROOT,
                env=env,
            )
            src_bin = tdir / "release/examples/ab"
            dst_bin = out_dir / arm
            shutil.copy2(src_bin, dst_bin)
            print(f"  -> {dst_bin} ({sha256_file(dst_bin)[:16]})", flush=True)


def run_ab_child(binary: Path, mode: str, threads: int, corpus: Path) -> dict:
    proc = subprocess.run(
        [str(binary), "child", mode, str(threads), str(corpus)],
        check=True,
        capture_output=True,
        text=True,
    )
    lines = [l for l in proc.stdout.splitlines() if l.strip()]
    return json.loads(lines[-1])


def verify_parity(builds: list[str]) -> None:
    corpora = {
        "wikidata": CORPORA_DIR / "wikidata.bz2",
        "wikidata_x4": CORPORA_DIR / "wikidata_x4.bz2",
        "text": CORPORA_DIR / "gen/text.bz2",
        "runs": CORPORA_DIR / "gen/runs.bz2",
        "records": CORPORA_DIR / "gen/records.bz2",
        "random": CORPORA_DIR / "gen/random.bz2",
        "pattern": CORPORA_DIR / "gen/pattern.bz2",
        "onebyte": CORPORA_DIR / "gen/onebyte.bz2",
    }
    routes = [
        ("mibz2-inmem-lent", 2),
        ("mibz2-inmem-lent", 4),
        ("mibz2-inmem", 4),
        ("mibz2-mem-lent", 4),
        ("mibz2-whole", 4),
        ("mibz2-oneshot", 1),
    ]
    total_checks = 0
    for bname in builds:
        for cname, cpath in corpora.items():
            # Skip redundant x4 oneshot/slow routes; still check x4 on inmem-lent, inmem, whole.
            c_routes = (
                [("mibz2-inmem-lent", 2), ("mibz2-inmem-lent", 4), ("mibz2-whole", 4)]
                if cname == "wikidata_x4"
                else routes
            )
            for mode, t in c_routes:
                ref = None
                for arm in ARMS:
                    rec = run_ab_child(BINS_DIR / bname / arm, mode, t, cpath)
                    if rec.get("err"):
                        raise AssertionError(f"FAIL {bname}/{arm} {cname} {mode} T={t}: {rec}")
                    sig = (rec["out"], rec["hash"])
                    if ref is None:
                        ref = sig
                    elif sig != ref:
                        raise AssertionError(
                            f"MISMATCH {bname}/{arm} {cname} {mode} T={t}: got {sig}, want {ref}"
                        )
                    total_checks += 1
        print(f"[parity] {bname}: all valid corpora/routes exact ({total_checks} cumulative checks)", flush=True)

    # Malformed-input parity: mutate real streams and verify identical `err_kind` across all 4 arms.
    wiki_bytes = (CORPORA_DIR / "wikidata.bz2").read_bytes()
    runs_bytes = (CORPORA_DIR / "gen/runs.bz2").read_bytes()
    malformed = {
        "empty_file": b"",
        "bad_magic": b"NOTBZIP2" + wiki_bytes[8:4096],
        "trunc_header": wiki_bytes[:3],
        "trunc_mid_block": wiki_bytes[:8192],
        "flip_block_crc": wiki_bytes[:10] + bytes([wiki_bytes[10] ^ 0xFF]) + wiki_bytes[11:40000],
        "flip_runs_payload": runs_bytes[:400] + bytes([runs_bytes[400] ^ 0x55]) + runs_bytes[401:],
        "trunc_runs_tail": runs_bytes[:-7],
        "garbage_suffix": runs_bytes + b"BZh9\x00\x00",
        "bad_level": b"BZh0" + wiki_bytes[4:4096],
        "flip_stream_crc": runs_bytes[:-2] + bytes([runs_bytes[-2] ^ 0x01]) + runs_bytes[-1:],
    }
    mal_checks = 0
    with tempfile.TemporaryDirectory() as td:
        td_p = Path(td)
        for mname, payload in malformed.items():
            mp = td_p / f"{mname}.bz2"
            mp.write_bytes(payload)
            for mode, t in [("mibz2-inmem-lent", 4), ("mibz2-whole", 4)]:
                ref_err = None
                for arm in ARMS:
                    rec = run_ab_child(BINS_DIR / "default" / arm, mode, t, mp)
                    sig = (bool(rec.get("err")), rec.get("err_kind"), rec.get("err_block"))
                    if ref_err is None:
                        ref_err = sig
                    elif sig != ref_err:
                        raise AssertionError(
                            f"MALFORMED MISMATCH {arm} {mname} {mode}: got {sig}, want {ref_err}"
                        )
                    mal_checks += 1
    print(f"[parity] malformed streams: 100% parity ({mal_checks} checks, 0 mismatches)", flush=True)


def run_callgrind(corpus_name: str, corpus_path: Path, mode: str, threads: int) -> dict:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    summary = {}
    events = ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm", "Bi", "Bim"]
    with tempfile.TemporaryDirectory() as td:
        for arm in ARMS:
            cg_out = Path(td) / f"{arm}.cg"
            cmd = [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--branch-sim=yes",
                "--LL=2097152,16,64",
                f"--callgrind-out-file={cg_out}",
                str(BINS_DIR / "default" / arm),
                "child",
                mode,
                str(threads),
                str(corpus_path),
            ]
            print(f"[callgrind] {corpus_name} {mode} T={threads} {arm} ...", flush=True)
            proc = subprocess.run(cmd, check=True, capture_output=True, text=True)
            rec = json.loads([l for l in proc.stdout.splitlines() if l.strip()][-1])
            if rec.get("err"):
                raise RuntimeError(f"callgrind decode err: {rec}")
            # Parse summary line from callgrind output file.
            ev_names = None
            ev_vals = None
            for line in cg_out.read_text(encoding="utf-8").splitlines():
                if line.startswith("events:"):
                    ev_names = line.split(":", 1)[1].split()
                elif line.startswith("summary:"):
                    ev_vals = [int(x) for x in line.split(":", 1)[1].split()]
            assert ev_names and ev_vals
            m = dict(zip(ev_names, ev_vals))
            summary[arm] = {e: m.get(e, 0) for e in events}
            summary[arm]["hash"] = rec["hash"]
            summary[arm]["out"] = rec["out"]
            print(
                f"  Ir={summary[arm]['Ir']/1e6:.2f}M Dr={summary[arm]['Dr']/1e6:.2f}M "
                f"Dw={summary[arm]['Dw']/1e6:.2f}M D1mw={summary[arm]['D1mw']/1e6:.3f}M "
                f"DLmr={summary[arm]['DLmr']/1e6:.3f}M DLmw={summary[arm]['DLmw']/1e6:.3f}M",
                flush=True,
            )
    out_p = RESULTS_DIR / f"callgrind_{corpus_name}_{mode}_t{threads}.json"
    out_p.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")
    return summary


def run_paired_suite(
    suite_name: str,
    bname: str,
    corpus_path: Path,
    mode: str,
    threads: int,
    rounds: int,
    warmups: int = 1,
    seed: int = 20261215,
) -> dict:
    RESULTS_DIR.mkdir(parents=True, exist_ok=True)
    rng = random.Random(seed)
    jsonl_p = RESULTS_DIR / f"{suite_name}_{bname}_{mode}_t{threads}.jsonl"
    rows = []
    pairs: dict[int, dict[str, dict]] = defaultdict(dict)

    print(
        f"[bench] {suite_name} build={bname} mode={mode} T={threads} rounds={rounds} (+{warmups}w)",
        flush=True,
    )
    for r in range(-warmups, rounds):
        order = list(ARMS)
        rng.shuffle(order)
        for arm in order:
            rec = run_ab_child(BINS_DIR / bname / arm, mode, threads, corpus_path)
            if rec.get("err"):
                raise RuntimeError(f"bench err {bname}/{arm}: {rec}")
            row = {
                "suite": suite_name,
                "build": bname,
                "mode": mode,
                "threads": threads,
                "round": r,
                "warmup": r < 0,
                "arm": arm,
                "wall": rec["wall"],
                "cpu": rec["cpu"],
                "rss_kb": rec["rss_kb"],
                "read_s": rec.get("read_s"),
                "api_s": rec.get("api_s"),
                "last_byte_s": rec.get("last_byte_s"),
                "verify_s": rec.get("verify_s"),
                "out": rec["out"],
                "hash": rec["hash"],
            }
            # Derived resident decode span:
            # - whole-output: api_s (complete Vec return) AND api_s + verify_s (with full verification)
            # - inmem/mem lent/read: last_byte_s - read_s (input already in memory through EOF consumption)
            if row["api_s"] is not None:
                row["resident_s"] = row["api_s"]
            elif row["last_byte_s"] is not None and row["read_s"] is not None:
                row["resident_s"] = row["last_byte_s"] - row["read_s"]
            else:
                row["resident_s"] = row["wall"]
            rows.append(row)
            if r >= 0:
                pairs[r][arm] = row

    jsonl_p.write_text("\n".join(json.dumps(x) for x in rows) + "\n", encoding="utf-8")

    # Verify identical hashes across all measured rows.
    hashes = {x["hash"] for x in rows if not x["warmup"]}
    assert len(hashes) == 1, f"hash mismatch in {suite_name}: {hashes}"

    pair_list = [pairs[r] for r in sorted(pairs)]
    summary = {
        "suite": suite_name,
        "build": bname,
        "mode": mode,
        "threads": threads,
        "rounds": rounds,
        "hash": next(iter(hashes)),
        "medians": {},
        "ratios": {},
    }
    for arm in ARMS:
        vals = [p[arm] for p in pair_list]
        summary["medians"][arm] = {
            "wall_ms": 1000.0 * statistics.median(v["wall"] for v in vals),
            "resident_ms": 1000.0 * statistics.median(v["resident_s"] for v in vals),
            "cpu_ms": 1000.0 * statistics.median(v["cpu"] for v in vals),
            "rss_mib": statistics.median(v["rss_kb"] for v in vals) / 1024.0,
        }
    for metric in ("cpu", "wall", "resident_s", "rss_kb"):
        summary["ratios"][metric] = {}
        for a, b in (
            ("settle", "stock"),
            ("selfdesc", "stock"),
            ("composed", "stock"),
            ("composed", "settle"),
            ("composed", "selfdesc"),
        ):
            rels = [p[a][metric] / p[b][metric] for p in pair_list]
            pt, lo, hi = geo_ci(rels)
            wins = sum(1 for x in rels if x < 1.0)
            summary["ratios"][metric][f"{a}/{b}"] = {
                "ratio": pt,
                "lo": lo,
                "hi": hi,
                "wins": wins,
                "n": len(rels),
            }
        # 2x2 factorial interaction: (composed/settle) / (selfdesc/stock) = (composed*stock)/(settle*selfdesc)
        inter = [
            (p["composed"][metric] * p["stock"][metric])
            / (p["settle"][metric] * p["selfdesc"][metric])
            for p in pair_list
        ]
        pt, lo, hi = geo_ci(inter)
        summary["ratios"][metric]["interaction"] = {"ratio": pt, "lo": lo, "hi": hi, "n": len(inter)}

    sum_p = RESULTS_DIR / f"{suite_name}_{bname}_{mode}_t{threads}_summary.json"
    sum_p.write_text(json.dumps(summary, indent=2) + "\n", encoding="utf-8")

    # Compact console readout
    print(f"  Summary ({suite_name} {bname} {mode} T={threads}, n={rounds}):")
    for arm in ARMS:
        m = summary["medians"][arm]
        print(
            f"    {arm:8s}: cpu={m['cpu_ms']:8.1f} ms  res={m['resident_ms']:8.1f} ms  "
            f"wall={m['wall_ms']:8.1f} ms  rss={m['rss_mib']:6.1f} MiB"
        )
    for k in ("settle/stock", "selfdesc/stock", "composed/stock", "composed/settle", "interaction"):
        c = summary["ratios"]["cpu"][k]
        w = summary["ratios"]["resident_s"][k]
        ws = f" {c['wins']}/{c['n']}" if "wins" in c else ""
        print(
            f"    {k:16s}: cpu {c['ratio']:.4f} [{c['lo']:.4f}, {c['hi']:.4f}]{ws}  "
            f"res {w['ratio']:.4f} [{w['lo']:.4f}, {w['hi']:.4f}]",
            flush=True,
        )
    return summary


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)

    b = sub.add_parser("build")
    b.add_argument("--builds", nargs="+", default=["default", "jcc32"])
    b.add_argument("--arms", nargs="+", default=list(ARMS))

    p = sub.add_parser("parity")
    p.add_argument("--builds", nargs="+", default=["default", "jcc32"])

    cg = sub.add_parser("callgrind")
    cg.add_argument("--corpus", required=True)
    cg.add_argument("--name", required=True)
    cg.add_argument("--mode", default="mibz2-inmem-lent")
    cg.add_argument("--threads", type=int, default=4)

    bm = sub.add_parser("bench")
    bm.add_argument("--suite", required=True)
    bm.add_argument("--build", default="default", choices=tuple(BUILDS))
    bm.add_argument("--corpus", required=True)
    bm.add_argument("--mode", required=True)
    bm.add_argument("--threads", type=int, default=4)
    bm.add_argument("--rounds", type=int, default=7)
    bm.add_argument("--warmups", type=int, default=1)

    args = ap.parse_args()
    if args.cmd == "build":
        build_arms(args.builds, args.arms)
    elif args.cmd == "parity":
        verify_parity(args.builds)
    elif args.cmd == "callgrind":
        run_callgrind(args.name, Path(args.corpus), args.mode, args.threads)
    elif args.cmd == "bench":
        run_paired_suite(
            args.suite,
            args.build,
            Path(args.corpus),
            args.mode,
            args.threads,
            args.rounds,
            args.warmups,
        )


if __name__ == "__main__":
    main()
