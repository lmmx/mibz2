#!/usr/bin/env python3
"""Independently summarize raw TSVs and generate SHA-256 manifest for segmented-inplace-lfk."""

import hashlib
import statistics
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DATA = ROOT / "data"


def load_tsv(path: Path):
    rows = []
    with path.open() as f:
        header = None
        for line in f:
            parts = line.rstrip("\n").split("\t")
            if not parts or not parts[0]:
                continue
            if header is None:
                header = parts
                continue
            if len(parts) == len(header):
                rows.append(dict(zip(header, parts)))
    return rows


def summarize_blocks(path: Path, label: str):
    rows = load_tsv(path)
    by_ca = defaultdict(list)
    meta = {}
    for r in rows:
        corpus = r["corpus"]
        if corpus == "wikidata_nonopen":
            continue
        arm = r["arm"]
        by_ca[(corpus, arm)].append(float(r["cpu_ms"]))
        meta[(corpus, arm)] = (int(r["bwt_bytes"]), float(r["peak_KiB"]))

    print(f"\n=== {label} ({path.name}) ===")
    print(
        f"{'corpus':<10} {'arm':<16} {'med_ms':>8} {'min':>7} {'max':>7} "
        f"{'spread':>6} {'valid':>5} {'vs_safe':>7} {'vs_prod':>7} {'ns/B':>6} {'pk_KiB':>8}"
    )
    for corpus in ["docs_md", "src_rs", "repo_json", "text", "records", "random"]:
        if (corpus, "v4a_ctrl_safe") not in by_ca:
            continue
        cs_vals = by_ca[(corpus, "v4a_ctrl_safe")]
        ps_vals = by_ca[(corpus, "prod_seg")]
        cs_med = statistics.median(cs_vals)
        ps_med = statistics.median(ps_vals)
        cs_spr = max(cs_vals) / min(cs_vals) if min(cs_vals) > 0 else 99.0
        ps_spr = max(ps_vals) / min(ps_vals) if min(ps_vals) > 0 else 99.0
        ctrl_valid = cs_spr <= 1.25 and ps_spr <= 1.25
        for arm in [
            "prod_seg",
            "v4a_ctrl_safe",
            "v4b_16x112",
            "v4b_28x64",
            "v4c_32x56",
            "v4c_42x42",
            "v4d_cascade1280",
        ]:
            vals = by_ca.get((corpus, arm))
            if not vals:
                continue
            med = statistics.median(vals)
            mn, mx = min(vals), max(vals)
            spr = mx / mn if mn > 0 else 99.0
            bwt_b, pk = meta[(corpus, arm)]
            nsb = med * 1e6 / bwt_b
            vtag = "VALID" if ctrl_valid and spr <= 1.25 else "VOID"
            print(
                f"{corpus:<10} {arm:<16} {med:8.2f} {mn:7.2f} {mx:7.2f} "
                f"{spr:6.3f} {vtag:>5} {med/cs_med:7.3f} {med/ps_med:7.3f} {nsb:6.2f} {pk:8.1f}"
            )


def summarize_stream(path: Path, label: str):
    rows = load_tsv(path)
    by_ca = defaultdict(list)
    for r in rows:
        by_ca[(r["corpus"], r["arm"])].append(float(r["cpu_ms"]))
    print(f"\n=== {label} ({path.name}) ===")
    print(f"{'corpus':<10} {'arm':<16} {'med_ms':>8} {'spread':>6} {'valid':>5} {'vs_safe':>7} {'vs_prod':>7}")
    for corpus in ["docs_md", "src_rs", "repo_json", "text", "records", "random"]:
        if (corpus, "v4a_ctrl_safe") not in by_ca:
            continue
        cs_med = statistics.median(by_ca[(corpus, "v4a_ctrl_safe")])
        ps_med = statistics.median(by_ca[(corpus, "prod_seg")])
        for arm in ["prod_seg", "v4a_ctrl_safe", "v4b_28x64", "v4c_32x56", "v4d_cascade1280"]:
            vals = by_ca.get((corpus, arm))
            if not vals:
                continue
            med = statistics.median(vals)
            spr = max(vals) / min(vals) if min(vals) > 0 else 99.0
            vtag = "VALID" if spr <= 1.25 else "VOID"
            print(
                f"{corpus:<10} {arm:<16} {med:8.2f} {spr:6.3f} {vtag:>5} "
                f"{med/cs_med:7.3f} {med/ps_med:7.3f}"
            )


def summarize_dissect(path: Path, label: str):
    rows = load_tsv(path)
    print(f"\n=== {label} ({path.name}) ===")
    print(
        f"{'corpus':<10} {'mode':<20} {'p1_ns/B':>7} {'p2_ns/B':>7} "
        f"{'wk_ns/B':>7} {'tot_ns/B':>8} {'wk_save':>7} {'p2/save':>7} {'B/step':>6}"
    )
    ctrl_wk = {}
    for r in rows:
        if r["mode"] == "v4a_ctrl_safe":
            ctrl_wk[r["corpus"]] = float(r["walk_asm_ns_B"])
    for r in rows:
        c = r["corpus"]
        p1 = float(r["pass1_ns_B"])
        p2 = float(r["pass2_ns_B"])
        wk = float(r["walk_asm_ns_B"])
        tot = float(r["total_ns_B"])
        save = ctrl_wk.get(c, wk) - wk
        ratio = p2 / save if save > 0.05 else float("inf")
        bps = float(r["bytes_per_step"])
        print(
            f"{c:<10} {r['mode']:<20} {p1:7.3f} {p2:7.3f} {wk:7.3f} "
            f"{tot:8.3f} {save:7.3f} {ratio:7.2f} {bps:6.3f}"
        )


def write_manifest():
    files = sorted(
        p for p in DATA.iterdir() if p.is_file() and p.name != "MANIFEST.sha256"
    )
    lines = []
    for p in files:
        h = hashlib.sha256(p.read_bytes()).hexdigest()
        lines.append(f"{h}  {p.name}")
    (DATA / "MANIFEST.sha256").write_text("\n".join(lines) + "\n")
    print(f"\nWrote MANIFEST.sha256 with {len(lines)} files.")


def main():
    for name, label in [
        ("dissect_baseline.tsv", "Dissect Baseline"),
        ("dissect_native.tsv", "Dissect Native"),
        ("dissect_jcc32.tsv", "Dissect JCC-32B"),
    ]:
        p = DATA / name
        if p.exists():
            summarize_dissect(p, label)

    for name, label in [
        ("blocks_baseline_warm.tsv", "Blocks Baseline WARM"),
        ("blocks_baseline_evict64.tsv", "Blocks Baseline EVICT64"),
        ("blocks_native_warm.tsv", "Blocks Native WARM"),
        ("blocks_jcc32_warm.tsv", "Blocks JCC-32B WARM"),
    ]:
        p = DATA / name
        if p.exists():
            summarize_blocks(p, label)

    for name, label in [
        ("stream_baseline_warm.tsv", "Full-Stream Baseline WARM"),
        ("stream_native_warm.tsv", "Full-Stream Native WARM"),
    ]:
        p = DATA / name
        if p.exists():
            summarize_stream(p, label)

    write_manifest()


if __name__ == "__main__":
    main()
