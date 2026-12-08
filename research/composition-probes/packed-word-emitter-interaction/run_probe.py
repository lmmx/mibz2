#!/usr/bin/env python3
"""Reproducible verification, Callgrind, objdump, and paired-timing runner for
`decoder-composition--packed-word-emitter-interaction`.
"""

from __future__ import annotations

import argparse
import bz2
import hashlib
import json
import math
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

ALL_ARMS = [
    "S0_shipped",
    "E0_W0_coupled4_split16",
    "E0_W1_coupled4_packed16",
    "E0_W2_coupled4_packed16_cl",
    "E0_W3_coupled4_packed32_cl",
    "E1_W0_chunk8_split16",
    "E1_W1_chunk8_packed16",
    "E1_W2_chunk8_packed16_cl",
    "E1_W3_chunk8_packed32_cl",
    "E2_W0_tape8_split16",
    "E2_W1_tape8_packed16",
    "E2_W2_tape8_packed16_cl",
    "E2_W3_tape8_packed32_cl",
]

# Two-sided 95% Student-t critical values by degrees of freedom (df = n - 1).
T95 = {
    1: 12.7062, 2: 4.3027, 3: 3.1824, 4: 2.7764, 5: 2.5706,
    6: 2.4469, 7: 2.3646, 8: 2.3060, 9: 2.2622, 10: 2.2281,
    11: 2.2010, 12: 2.1788, 13: 2.1604, 14: 2.1448, 15: 2.1314,
}


def paired_ratio_ci(cand: list[float], base: list[float]) -> tuple[float, float, float, int]:
    assert len(cand) == len(base) and len(cand) >= 2
    logs = [math.log(c / b) for c, b in zip(cand, base)]
    n = len(logs)
    mean = sum(logs) / n
    var = sum((x - mean) ** 2 for x in logs) / (n - 1)
    se = math.sqrt(var / n)
    t = T95.get(n - 1, 2.0)
    gm = math.exp(mean)
    lo = math.exp(mean - t * se)
    hi = math.exp(mean + t * se)
    wins = sum(1 for c, b in zip(cand, base) if c < b)
    return gm, lo, hi, wins


def median(xs: list[float]) -> float:
    s = sorted(xs)
    m = len(s)
    return s[m // 2] if m % 2 else 0.5 * (s[m // 2 - 1] + s[m // 2])


def iqr_over_med(xs: list[float]) -> float:
    s = sorted(xs)
    n = len(s)
    q1 = s[n // 4]
    q3 = s[(3 * n) // 4]
    med = median(s)
    return (q3 - q1) / med if med > 0 else 0.0


def libbzip2_ref(path: Path) -> tuple[int, str]:
    h = hashlib.sha256()
    n = 0
    with path.open("rb") as f:
        while True:
            chunk = f.read(1 << 20)
            if not chunk:
                break
            # Multi-stream aware bz2 decoding via BZ2File
            break
    with bz2.open(path, "rb") as f:
        while True:
            chunk = f.read(1 << 20)
            if not chunk:
                break
            h.update(chunk)
            n += len(chunk)
    return n, h.hexdigest()


def run_verify(
    exe: Path,
    corpora: dict[str, Path],
    out_tsv: Path,
    threads_list: list[int],
    arms: list[str] | None = None,
) -> None:
    verify_arms = arms if arms else ALL_ARMS
    refs = {name: libbzip2_ref(p) for name, p in corpora.items()}
    rows = [
        "corpus\tthreads\tarm\tbytes\tsha256_ok\topen_blocks\tfallback_blocks\tpeak_scratch_bytes"
    ]
    total_checks = 0
    expected_routes: dict[tuple[str, int], tuple[int, int]] = {}
    for cname, cpath in corpora.items():
        ref_len, ref_sha = refs[cname]
        for threads in threads_list:
            for arm in verify_arms:
                proc = subprocess.Popen(
                    [str(exe), "verify", arm, str(cpath), str(threads)],
                    stdout=subprocess.PIPE,
                    stderr=subprocess.PIPE,
                )
                h = hashlib.sha256()
                got_len = 0
                assert proc.stdout is not None
                while True:
                    chunk = proc.stdout.read(1 << 20)
                    if not chunk:
                        break
                    h.update(chunk)
                    got_len += len(chunk)
                _, err_bytes = proc.communicate()
                if proc.returncode != 0:
                    raise RuntimeError(
                        f"verify FAILED {cname} t={threads} {arm}: rc={proc.returncode} {err_bytes.decode()}"
                    )
                meta = json.loads(err_bytes.decode().strip().splitlines()[-1])
                sha = h.hexdigest()
                ok = (got_len == ref_len) and (sha == ref_sha)
                if not ok:
                    raise RuntimeError(
                        f"SHA-256 MISMATCH {cname} t={threads} {arm}: got {got_len}/{sha} vs ref {ref_len}/{ref_sha}"
                    )
                open_b = meta["open_blocks"]
                fb_b = meta["fallback_blocks"]
                sb = meta["peak_scratch_bytes"]
                if arm != "S0_shipped":
                    key = (cname, threads)
                    if key not in expected_routes:
                        expected_routes[key] = (open_b, fb_b)
                    elif expected_routes[key] != (open_b, fb_b):
                        raise RuntimeError(
                            f"ROUTE MISMATCH {cname} t={threads} {arm}: {(open_b, fb_b)} vs {expected_routes[key]}"
                        )
                rows.append(f"{cname}\t{threads}\t{arm}\t{got_len}\tOK\t{open_b}\t{fb_b}\t{sb}")
                total_checks += 1
            print(
                f"VERIFIED {cname} t={threads}: {len(verify_arms)}/{len(verify_arms)} arms exact "
                f"({ref_len} B, open/fb={expected_routes.get((cname, threads))})",
                flush=True,
            )
    out_tsv.write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"ALL {total_checks}/{total_checks} FULL-OUTPUT SHA-256 & ROUTE PARITY CHECKS PASSED.")


def parse_callgrind(cg_file: Path) -> tuple[dict[str, int], dict[str, dict[str, int]]]:
    events: list[str] = []
    totals: dict[str, int] = {}
    fn_map: dict[str, str] = {}
    cur_fn = ""
    phase_sums: dict[str, dict[str, int]] = {}

    def bucket(fn: str) -> str:
        if "walk_coupled4" in fn or "CoupledWalk" in fn or "lanes::walk" in fn or "lanes::Walk" in fn:
            return "walk_coupled"
        if "chase_batch" in fn or "chase_tape_k" in fn:
            return "walk_chase"
        if "spell_slab_leaf" in fn or "spell_direct_out_leaf" in fn or "spell_cycle_leaf" in fn:
            return "walk_spell"
        if "assemble_slabs" in fn:
            return "walk_assemble"
        if "walk_chunk8" in fn or "walk_tape8" in fn or "ChunkWalk" in fn:
            return "walk_other"
        if "induced" in fn or "Elim" in fn or "Dictionary" in fn:
            return "construct_endpoint"
        if "pass1" in fn or "outq" in fn or "Queues" in fn:
            return "construct_pass1"
        if "wire_fwd_edges" in fn or "Reader" in fn:
            return "construct_wire"
        return "other"

    skip_call_cost = False
    with cg_file.open("r", encoding="utf-8", errors="replace") as f:
        for line in f:
            if line.startswith("events:"):
                events = line.split(":", 1)[1].strip().split()
            elif line.startswith("summary:"):
                vals = [int(x) for x in line.split(":", 1)[1].strip().split()]
                totals = dict(zip(events, vals))
            elif line.startswith("fn="):
                skip_call_cost = False
                rest = line[3:].strip()
                m = re.match(r"\((\d+)\)\s*(.*)", rest)
                if m:
                    fid, name = m.group(1), m.group(2)
                    if name:
                        fn_map[fid] = name
                    cur_fn = fn_map.get(fid, "")
                else:
                    cur_fn = rest
            elif line.startswith("cfn="):
                rest = line[4:].strip()
                m = re.match(r"\((\d+)\)\s*(.*)", rest)
                if m and m.group(2):
                    fn_map[m.group(1)] = m.group(2)
            elif line.startswith("calls="):
                skip_call_cost = True
            elif line and (line[0].isdigit() or line.startswith("+") or line.startswith("-") or line.startswith("*")):
                if skip_call_cost:
                    skip_call_cost = False
                    continue
                parts = line.split()
                if len(parts) >= 2 and events:
                    b = bucket(cur_fn)
                    d = phase_sums.setdefault(b, {e: 0 for e in events})
                    for e, val in zip(events, parts[1:]):
                        try:
                            d[e] += int(val)
                        except ValueError:
                            break
    return totals, phase_sums


def run_callgrind(
    exe: Path,
    input_bz2: Path,
    ll_spec: str,
    out_tsv: Path,
    arms: list[str],
    jobs: int = 1,
) -> None:
    from concurrent.futures import ThreadPoolExecutor

    cols = ["Ir", "Dr", "Dw", "D1mr", "D1mw", "DLmr", "DLmw", "Bc", "Bcm", "Bi"]
    header = (
        ["arm"]
        + [f"tot_{c}" for c in cols]
        + [f"walk_{c}" for c in ["Ir", "D1mr", "DLmr", "DLmw", "Bc", "Bcm", "Bi"]]
        + ["chase_Ir", "spell_Ir", "assemble_Ir", "endpoint_Ir", "pass1_Ir", "wire_Ir"]
    )
    with tempfile.TemporaryDirectory() as td:
        td_path = Path(td)

        def one_arm(arm: str) -> str:
            cg_out = td_path / f"{arm}.cg"
            cmd = [
                "valgrind",
                "--tool=callgrind",
                "--cache-sim=yes",
                "--branch-sim=yes",
                "--I1=32768,8,64",
                "--D1=32768,8,64",
                f"--LL={ll_spec}",
                f"--callgrind-out-file={cg_out}",
                str(exe),
                "callgrind",
                arm,
                str(input_bz2),
            ]
            subprocess.run(cmd, capture_output=True, text=True, check=True)
            totals, phases = parse_callgrind(cg_out)
            walk_buckets = ["walk_coupled", "walk_chase", "walk_spell", "walk_assemble", "walk_other"]
            walk_sum = {
                c: sum(phases.get(b, {}).get(c, 0) for b in walk_buckets)
                for c in ["Ir", "D1mr", "DLmr", "DLmw", "Bc", "Bcm", "Bi"]
            }
            row = (
                [arm]
                + [str(totals.get(c, 0)) for c in cols]
                + [str(walk_sum[c]) for c in ["Ir", "D1mr", "DLmr", "DLmw", "Bc", "Bcm", "Bi"]]
                + [
                    str(phases.get("walk_chase", {}).get("Ir", 0)),
                    str(phases.get("walk_spell", {}).get("Ir", 0)),
                    str(phases.get("walk_assemble", {}).get("Ir", 0)),
                    str(phases.get("construct_endpoint", {}).get("Ir", 0)),
                    str(phases.get("construct_pass1", {}).get("Ir", 0)),
                    str(phases.get("construct_wire", {}).get("Ir", 0)),
                ]
            )
            print(
                f"CG [{ll_spec}] {arm}: tot_Ir={totals.get('Ir',0)/1e6:.2f}M "
                f"walk_Ir={walk_sum['Ir']/1e6:.2f}M Bcm={totals.get('Bcm',0)/1e3:.1f}k "
                f"Bi={totals.get('Bi',0)/1e3:.1f}k DLmr={totals.get('DLmr',0)/1e3:.1f}k "
                f"DLmw={totals.get('DLmw',0)/1e3:.1f}k",
                flush=True,
            )
            return "\t".join(row)

        if jobs > 1:
            with ThreadPoolExecutor(max_workers=jobs) as ex:
                body = list(ex.map(one_arm, arms))
        else:
            body = [one_arm(arm) for arm in arms]
    out_tsv.write_text("\n".join(["\t".join(header)] + body) + "\n", encoding="utf-8")


def run_objdump_audit(exe: Path, out_tsv: Path) -> None:
    r = subprocess.run(["objdump", "-d", "-C", str(exe)], capture_output=True, text=True, check=True)
    patterns = [
        "CoupledWalk",
        "spell_slab_leaf",
        "spell_direct_out_leaf",
        "spell_cycle_leaf",
        "chase_batch",
        "chase_tape_k",
        "assemble_slabs",
    ]
    rows = ["symbol\tinsns\trsp_ops\tvzeroupper\tcall_memcpy"]
    cur_sym = None
    insns = rsp_ops = vzu = memcpy_calls = 0

    def flush():
        nonlocal cur_sym, insns, rsp_ops, vzu, memcpy_calls
        if cur_sym and any(p in cur_sym for p in patterns):
            rows.append(f"{cur_sym}\t{insns}\t{rsp_ops}\t{vzu}\t{memcpy_calls}")
        cur_sym = None
        insns = rsp_ops = vzu = memcpy_calls = 0

    for line in r.stdout.splitlines():
        if line.endswith(">:") and "<" in line:
            flush()
            cur_sym = line.split("<", 1)[1][:-2]
        elif cur_sym is not None and "\t" in line:
            parts = line.split("\t")
            if len(parts) >= 3:
                asm = parts[2].strip()
                if asm:
                    insns += 1
                    if "%rsp" in asm:
                        rsp_ops += 1
                    if "vzeroupper" in asm:
                        vzu += 1
                    if "memcpy" in asm:
                        memcpy_calls += 1
    flush()
    out_tsv.write_text("\n".join(rows) + "\n", encoding="utf-8")
    print(f"OBJDUMP AUDIT: wrote {len(rows)-1} hot symbols to {out_tsv}")


def run_one_timed(exe: Path, arm: str, corpus: Path, threads: int, cold_mb: int, repeats: int, pin_cpu0: bool) -> dict:
    if cold_mb > 0:
        flush_cmd = [str(exe), "flush", str(cold_mb)]
        if pin_cpu0 and threads == 1:
            flush_cmd = ["taskset", "-c", "0"] + flush_cmd
        subprocess.run(flush_cmd, check=True)
    cmd = [str(exe), "time", arm, str(corpus), str(threads), "0", str(repeats)]
    if pin_cpu0 and threads == 1:
        cmd = ["taskset", "-c", "0"] + cmd
    # Fork/wait4 to get exact kernel ru_utime + ru_stime across all threads in child.
    r_fd, w_fd = os.pipe()
    pid = os.fork()
    if pid == 0:
        os.close(r_fd)
        os.dup2(w_fd, 1)
        os.close(w_fd)
        os.execvp(cmd[0], cmd)
    os.close(w_fd)
    chunks = []
    while True:
        buf = os.read(r_fd, 65536)
        if not buf:
            break
        chunks.append(buf)
    os.close(r_fd)
    _, status, rusage = os.wait4(pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"timed child failed: {cmd} status={status}")
    data = json.loads(b"".join(chunks).decode().strip())
    data["cpu_s"] = (rusage.ru_utime + rusage.ru_stime) / repeats
    data["maxrss_kib"] = rusage.ru_maxrss
    return data


def run_bench(
    exe: Path,
    corpora: dict[str, Path],
    arms: list[str],
    threads: int,
    rounds: int,
    cold_mb: int,
    repeats: int,
    raw_tsv: Path,
    summary_tsv: Path,
) -> None:
    raw_rows = [
        "corpus\tthreads\tround\tpos\tarm\twall_s\tcpu_s\trss_kib\topen_blocks\tfallback_blocks\tpeak_scratch_bytes"
    ]
    by_corpus_arm: dict[tuple[str, str], list[dict]] = {}
    for cname, cpath in corpora.items():
        # Warmup once on first arm (discarded).
        run_one_timed(exe, arms[0], cpath, threads, cold_mb, 1, pin_cpu0=(threads == 1))
        for r in range(rounds):
            # Rotate + reverse order across rounds to cancel drift.
            rot = r % len(arms)
            order = arms[rot:] + arms[:rot]
            if r % 2 == 1:
                order = list(reversed(order))
            for pos, arm in enumerate(order):
                res = run_one_timed(
                    exe, arm, cpath, threads, cold_mb, repeats, pin_cpu0=(threads == 1)
                )
                by_corpus_arm.setdefault((cname, arm), []).append(res)
                raw_rows.append(
                    f"{cname}\t{threads}\t{r}\t{pos}\t{arm}\t{res['wall_s']:.9f}\t"
                    f"{res['cpu_s']:.9f}\t{res['rss_kib']}\t{res['open_blocks']}\t"
                    f"{res['fallback_blocks']}\t{res['peak_scratch_bytes']}"
                )
        print(f"BENCH DONE {cname} t={threads} ({rounds} rounds x {len(arms)} arms)", flush=True)

    raw_tsv.write_text("\n".join(raw_rows) + "\n", encoding="utf-8")

    # Summary vs S0_shipped and vs E0_W0_coupled4_split16 (whichever are present).
    sum_rows = [
        "corpus\tthreads\tarm\tmed_cpu_ms\tmed_wall_ms\tiqr_cpu\tmed_rss_kib\tscratch_kib\t"
        "vs_S0_cpu_gm\tvs_S0_lo\tvs_S0_hi\tvs_S0_wins\t"
        "vs_E0W0_cpu_gm\tvs_E0W0_lo\tvs_E0W0_hi\tvs_E0W0_wins\t"
        "vs_S0_wall_gm\tvs_S0_wall_lo\tvs_S0_wall_hi"
    ]
    for cname in corpora:
        s0_recs = by_corpus_arm.get((cname, "S0_shipped"))
        e0_recs = by_corpus_arm.get((cname, "E0_W0_coupled4_split16"))
        for arm in arms:
            recs = by_corpus_arm[(cname, arm)]
            cpus = [x["cpu_s"] for x in recs]
            walls = [x["wall_s"] for x in recs]
            rss = median([float(x["rss_kib"]) for x in recs])
            sb = max(x["peak_scratch_bytes"] for x in recs) / 1024.0
            s0_str = "NA\tNA\tNA\tNA"
            s0_w_str = "NA\tNA\tNA"
            if s0_recs:
                gm, lo, hi, w = paired_ratio_ci(cpus, [x["cpu_s"] for x in s0_recs])
                s0_str = f"{gm:.6f}\t{lo:.6f}\t{hi:.6f}\t{w}/{rounds}"
                wgm, wlo, whi, _ = paired_ratio_ci(walls, [x["wall_s"] for x in s0_recs])
                s0_w_str = f"{wgm:.6f}\t{wlo:.6f}\t{whi:.6f}"
            e0_str = "NA\tNA\tNA\tNA"
            if e0_recs:
                gm, lo, hi, w = paired_ratio_ci(cpus, [x["cpu_s"] for x in e0_recs])
                e0_str = f"{gm:.6f}\t{lo:.6f}\t{hi:.6f}\t{w}/{rounds}"
            sum_rows.append(
                f"{cname}\t{threads}\t{arm}\t{median(cpus)*1e3:.3f}\t{median(walls)*1e3:.3f}\t"
                f"{iqr_over_med(cpus):.4f}\t{rss:.0f}\t{sb:.1f}\t{s0_str}\t{e0_str}\t{s0_w_str}"
            )
    summary_tsv.write_text("\n".join(sum_rows) + "\n", encoding="utf-8")


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--exe", type=Path, required=True)
    p.add_argument("--corpora-dir", type=Path, required=True)
    p.add_argument("--out-dir", type=Path, required=True)
    p.add_argument("--mode", choices=["verify", "callgrind", "objdump", "bench"], required=True)
    p.add_argument("--tag", default="default")
    p.add_argument("--threads", type=int, default=1)
    p.add_argument("--rounds", type=int, default=9)
    p.add_argument("--cold-mb", type=int, default=64)
    p.add_argument("--repeats", type=int, default=1)
    p.add_argument("--panel", choices=["wikidata", "guards", "all"], default="wikidata")
    p.add_argument("--arms", default="")
    p.add_argument("--ll", default="262144,8,64")
    p.add_argument("--jobs", type=int, default=1)
    args = p.parse_args()

    args.out_dir.mkdir(parents=True, exist_ok=True)
    arms = [a.strip() for a in args.arms.split(",") if a.strip()] if args.arms else ALL_ARMS

    wiki = args.corpora_dir / "wikidata.bz2"
    wiki3 = args.corpora_dir / "wikidata_w00_02.bz2"
    guards_dir = args.corpora_dir / "guards"
    guard_names = ["text", "records", "random", "runs", "pattern", "onebyte"]
    all_corpora = {"wikidata": wiki}
    for g in guard_names:
        all_corpora[g] = guards_dir / f"{g}.bz2"

    if args.mode == "verify":
        run_verify(args.exe, all_corpora, args.out_dir / f"verify_{args.tag}.tsv", [1, 2], arms=arms)
    elif args.mode == "callgrind":
        run_callgrind(args.exe, wiki3, args.ll, args.out_dir / f"callgrind_{args.tag}.tsv", arms, jobs=args.jobs)
    elif args.mode == "objdump":
        run_objdump_audit(args.exe, args.out_dir / f"objdump_{args.tag}.tsv")
    elif args.mode == "bench":
        if args.panel == "wikidata":
            selected = {"wikidata": wiki}
        elif args.panel == "guards":
            selected = {g: guards_dir / f"{g}.bz2" for g in guard_names}
        else:
            selected = all_corpora
        run_bench(
            args.exe,
            selected,
            arms,
            args.threads,
            args.rounds,
            args.cold_mb,
            args.repeats,
            args.out_dir / f"raw_{args.tag}.tsv",
            args.out_dir / f"summary_{args.tag}.tsv",
        )


if __name__ == "__main__":
    main()
