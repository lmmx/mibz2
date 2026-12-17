#!/usr/bin/env python3
"""Stage 2: Zero-dispatch separate-binary fat-LTO dual-build (`default` + `JCC-32B`)
confirmation on `wikidata_x4.bz2` (838.8 MB) and 5 guard corpora, plus `objdump` audit."""

import math
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
RESULTS = HERE / "results"
RESULTS.mkdir(exist_ok=True)

WIKIDATA_X4 = ROOT / "target/corpora/wikidata_x4.bz2"
WIKIDATA_X1 = ROOT / "target/corpora/wikidata.bz2"
GUARDS = [
    ("text", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2"),
    ("runs", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2"),
    ("pattern", ROOT / "research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2"),
    ("random", ROOT / "research/pooled-division/corpora/random.bz2"),
    ("records", ROOT / "research/pooled-division/corpora/records.bz2"),
]

JCC_FLAGS = "-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=jcc+fused+jmp"

T95 = {
    1: 12.706, 2: 4.303, 3: 3.182, 4: 2.776, 5: 2.571, 6: 2.447, 7: 2.365,
    8: 2.306, 9: 2.262, 10: 2.228, 11: 2.201, 12: 2.179,
}


def run_wait4(cmd: list[str]) -> tuple[str, float, int, int]:
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    _, status, ru = os.wait4(proc.pid, 0)
    out = proc.stdout.read()
    err = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\n{err}")
    cpu_ms = (ru.ru_utime + ru.ru_stime) * 1000.0
    return out, cpu_ms, ru.ru_minflt, ru.ru_maxrss


def geo_ci(ratios: list[float]) -> tuple[float, float, float]:
    logs = [math.log(r) for r in ratios]
    n = len(logs)
    mu = sum(logs) / n
    if n < 2:
        g = math.exp(mu)
        return g, g, g
    sd = math.sqrt(sum((x - mu) ** 2 for x in logs) / (n - 1))
    se = sd / math.sqrt(n)
    t = T95.get(n - 1, 2.0)
    return math.exp(mu), math.exp(mu - t * se), math.exp(mu + t * se)


def build_standalone(arm: str, build_kind: str) -> Path:
    tag = f"{arm}-{build_kind}"
    src_dir = ROOT / "target/pq-standalone" / tag
    tgt_dir = ROOT / "target/pq-standalone-target" / build_kind
    mode = "stock" if arm == "stock" else "standalone"
    stage_cmd = [
        sys.executable,
        str(HERE / "stage.py"),
        str(src_dir),
        "--mode",
        mode,
        "--fat-lto",
    ]
    if arm != "stock":
        stage_cmd += ["--arm", arm]
    subprocess.run(stage_cmd, check=True)

    env = os.environ.copy()
    env["RUSTUP_AUTO_INSTALL"] = "0"
    env["CARGO_TARGET_DIR"] = str(tgt_dir / arm)
    if build_kind == "jcc32":
        env["RUSTFLAGS"] = JCC_FLAGS
    else:
        env.pop("RUSTFLAGS", None)

    subprocess.run(
        [
            "cargo",
            "build",
            "--manifest-path",
            str(src_dir / "Cargo.toml"),
            "--release",
            "--locked",
            "--example",
            "pq_driver",
        ],
        env=env,
        check=True,
    )
    return tgt_dir / arm / "release/examples/pq_driver"


def audit_asm(binary: Path, arm: str) -> str:
    out = subprocess.check_output(["objdump", "-d", str(binary)], text=True)
    # Inspect hot functions for vzeroupper
    report = []
    for pat in ("run_phase1_avx2_pshufb", "spell_phase2", "try_walk_u16_composed", "spell_u16_wide"):
        m = re.finditer(rf"^[0-9a-f]+ <.*{pat}.*>:$", out, re.MULTILINE)
        matches = list(m)
        if not matches:
            continue
        for hit in matches:
            start = hit.start()
            nxt = out.find("\n\n", start)
            body = out[start:nxt] if nxt != -1 else out[start:]
            vzu = len(re.findall(r"\bvzeroupper\b", body))
            movups = len(re.findall(r"\bv?movdqu\b|\bv?movups\b", body))
            pshufb = len(re.findall(r"\bv?pshufb\b", body))
            header = hit.group(0).split("<", 1)[1].rstrip(">:")
            report.append(f"{arm}\t{header}\tvzeroupper={vzu}\tmovups/dqu={movups}\tpshufb={pshufb}")
    return "\n".join(report)


def paired_confirm(
    build_kind: str,
    stock_bin: Path,
    cand_bins: dict[str, Path],
    rounds: int = 8,
    guard_rounds: int = 4,
) -> None:
    print(f"\n================ Stage 2 ({build_kind}, fat-LTO) ================")
    routes = [
        ("wikidata_x4", WIKIDATA_X4, "pool_lent", 3, "2", rounds),
        ("wikidata_x4", WIKIDATA_X4, "pool_read", 3, "2", rounds),
        ("wikidata_x4", WIKIDATA_X4, "whole", 2, "auto", rounds),
        ("wikidata_x1", WIKIDATA_X1, "seq", 1, "auto", rounds),
    ]
    for gname, gpath in GUARDS:
        routes.append((gname, gpath, "pool_lent", 3, "2", guard_rounds))
        routes.append((gname, gpath, "whole", 2, "auto", guard_rounds))

    summary_lines = [
        "build\tcorpus\troute\tarm\twall_geo\twall_lo\twall_hi\tcpu_geo\tcpu_lo\tcpu_hi\t"
        "cpu_wins\tstock_wall_ms\tarm_wall_ms\tstock_cpu_ms\tarm_cpu_ms\tminflt_ratio\trss_ratio"
    ]
    raw_lines = ["build\tcorpus\troute\tround\torder\tarm\twall_ms\tcpu_ms\tminflt\tmaxrss_kb\thash"]

    for arm, cbin in cand_bins.items():
        print(f"\n--- Candidate: {arm} ({build_kind}) ---")
        for cname, cpath, route, threads, workers, nrounds in routes:
            wall_ratios = []
            cpu_ratios = []
            sws, aws, scs, acs, sfs, afs, srs, ars = [], [], [], [], [], [], [], []
            cpu_wins = 0
            ref_hash = None
            for r in range(nrounds):
                pair = [("stock", stock_bin), (arm, cbin)] if r % 2 == 0 else [(arm, cbin), ("stock", stock_bin)]
                rmap = {}
                for tag, bpath in pair:
                    out, cpu_ms, flt, rss = run_wait4(
                        [str(bpath), tag, "bench", route, str(cpath), str(threads), workers]
                    )
                    parts = out.strip().split("\t")
                    total, h, wall_ns = int(parts[4]), parts[5], int(parts[6])
                    if ref_hash is None:
                        ref_hash = (total, h)
                    else:
                        assert (total, h) == ref_hash, f"hash mismatch on {arm} {cname} {route}: {(total, h)} != {ref_hash}"
                    wall_ms = wall_ns / 1e6
                    rmap[tag] = (wall_ms, cpu_ms, flt, rss)
                    raw_lines.append(
                        f"{build_kind}\t{cname}\t{route}\t{r}\t{pair[0][0]}->{pair[1][0]}\t{tag}\t"
                        f"{wall_ms:.3f}\t{cpu_ms:.3f}\t{flt}\t{rss}\t{h}"
                    )
                sw, sc, sf, sr = rmap["stock"]
                aw, ac, af, ar = rmap[arm]
                wall_ratios.append(aw / sw)
                cpu_ratios.append(ac / sc)
                sws.append(sw); aws.append(aw)
                scs.append(sc); acs.append(ac)
                sfs.append(sf); afs.append(af)
                srs.append(sr); ars.append(ar)
                if ac < sc:
                    cpu_wins += 1
            wg, wlo, whi = geo_ci(wall_ratios)
            cg, clo, chi = geo_ci(cpu_ratios)
            flt_r = statistics.median(afs) / max(1, statistics.median(sfs))
            rss_r = statistics.median(ars) / max(1, statistics.median(srs))
            print(
                f"  {cname:11s} {route:9s} wall={wg:.4f} [{wlo:.4f},{whi:.4f}] "
                f"CPU={cg:.4f} [{clo:.4f},{chi:.4f}] ({cpu_wins}/{nrounds}) "
                f"med_wall={statistics.median(sws):.1f}->{statistics.median(aws):.1f}ms "
                f"flt={flt_r:.3f}x rss={rss_r:.4f}x"
            )
            summary_lines.append(
                f"{build_kind}\t{cname}\t{route}\t{arm}\t{wg:.5f}\t{wlo:.5f}\t{whi:.5f}\t"
                f"{cg:.5f}\t{clo:.5f}\t{chi:.5f}\t{cpu_wins}/{nrounds}\t"
                f"{statistics.median(sws):.2f}\t{statistics.median(aws):.2f}\t"
                f"{statistics.median(scs):.2f}\t{statistics.median(acs):.2f}\t{flt_r:.4f}\t{rss_r:.4f}"
            )

    (RESULTS / f"stage2_{build_kind}_summary.tsv").write_text("\n".join(summary_lines) + "\n")
    (RESULTS / f"stage2_{build_kind}_raw.tsv").write_text("\n".join(raw_lines) + "\n")


def main() -> None:
    build_kind = sys.argv[1]  # "default" or "jcc32"
    arms = sys.argv[2:] or ["p_u_s_o"]
    rounds = 6 if build_kind == "jcc32" else 8
    existing_stock = ROOT / "target/pq-target-stock/release/examples/pq_driver"
    if build_kind == "default" and existing_stock.exists():
        stock_bin = existing_stock
    else:
        stock_bin = build_standalone("stock", build_kind)
    cand_bins = {arm: build_standalone(arm, build_kind) for arm in arms}
    if build_kind == "default":
        audits = [audit_asm(b, a) for a, b in cand_bins.items()]
        audit_txt = "\n".join(x for x in audits if x)
        (RESULTS / "asm_audit.txt").write_text(audit_txt + "\n")
        print("\n=== Assembly Audit (default fat-LTO) ===\n" + audit_txt, flush=True)
    paired_confirm(build_kind, stock_bin, cand_bins, rounds=rounds, guard_rounds=4)


if __name__ == "__main__":
    main()
