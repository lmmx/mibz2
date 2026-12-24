#!/usr/bin/env python3
"""Witness 1 for synth/C/b-seed-sys-output-l3-evict.md: the memory traffic of the current direct x4 call.

Reads ONE immutable evidence bundle with `git show` (no fetch, no ref change), the counted bracket of which is
exactly the public `mibz2::decode_parallel` call (first call in a fresh process, ten threads, v0.5.35 sources
de62367f, i9-10900K; `research/explorations/contended-first-touch/ft_probe.rs:389-404`, `ft_run.py:173`):

    origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz   sha256 6239a09c...50fed8

It prints and writes (scripts/out/l3evict_imc.json):
  * in-situ memory-controller bytes per output byte (uncore_imc data_reads / data_writes, perf stat -a,
    bracketed by the control fifo), GB/s, share of the highest rate the same bundle saw (33.9 GB/s);
  * the bandwidth bound this traffic implies: the shortest call any body with the same bytes per output byte
    can have, and the bytes per output byte a 10 GB/s call can afford;
  * the floor (fresh-page writes from the same bundle's W=10 micro, plus the compressed input read twice:
    magic scan and Huffman) and the induced remainder, per x4 call, per block and per x1;
  * the in-situ core PMU groups (store-buffer-full and memory stall cycles, L2/LLC misses, RFOs) in ms x1.

Usage (repository root):  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_imc.py
"""
import hashlib
import io
import json
import os
import statistics
import subprocess
import sys
import tarfile

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), *[".."] * 6))
BLOB = "origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz"
SHA = "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8"
MEMBER = "run-20261223T164557Z/counts.jsonl"
OUT_BYTES = 838_800_784            # Wikidata x4 decoded (bundle rows: "len")
IN_BYTES = 4 * 11_854_933          # corpora/wikidata.bz2 (sha 82f65ace, the bundle's inputs.sha256) x4
BLOCKS_X4 = 4 * 233                # Open blocks (x1 233; runts carry no bytes worth pricing)
CEIL_GBS = 33.9                    # highest whole-machine IMC rate in this bundle (extras.txt)
TARGET_MS = 83.88                  # 10 GB/s on Wikidata x4
MIB = 2 ** 20


def rows():
    raw = subprocess.run(["git", "-C", REPO, "show", BLOB], capture_output=True, check=True).stdout
    got = hashlib.sha256(raw).hexdigest()
    if got != SHA:
        sys.exit(f"bundle sha256 {got} != {SHA}")
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        f = tf.extractfile(MEMBER)
        return [json.loads(l) for l in f.read().decode().splitlines() if l.strip()]


def med(xs):
    return statistics.median(xs)


def main():
    R = rows()
    out = {"bundle": BLOB, "sha256": SHA}
    # ---- in-situ IMC (the call) ----
    imc = {}
    for d in R:
        if d.get("phase") == "imc" and d["cell"].startswith("insitu"):
            c = d["counts"]
            rd, wr = c["uncore_imc/data_reads/"] * MIB, c["uncore_imc/data_writes/"] * MIB
            imc.setdefault(d["cell"], []).append(dict(call_ms=d["result"]["call_us"] / 1e3, rd=rd, wr=wr,
                                                      win_ms=float(d["imc_units"][0].split(",")[3]) / 1e6))
    s = {}
    for cell, reps in sorted(imc.items()):
        n = reps[0]
        tot = [r["rd"] + r["wr"] for r in reps]
        s[cell] = dict(
            reps=len(reps),
            read_B_per_B=[round(r["rd"] / OUT_BYTES, 3) for r in reps],
            write_B_per_B=[round(r["wr"] / OUT_BYTES, 3) for r in reps],
            total_B_per_B=[round(t / OUT_BYTES, 3) for t in tot],
            GBs=[round(t / 1e9 / (r["win_ms"] / 1e3), 2) for t, r in zip(tot, reps)],
            window_ms=[round(r["win_ms"], 1) for r in reps],
        )
    out["insitu_imc"] = s
    x = s["insitu-10"]
    bpb = med(x["total_B_per_B"])
    rbpb, wbpb = med(x["read_B_per_B"]), med(x["write_B_per_B"])
    gbs = med(x["GBs"])
    # ---- the bound ----
    min_wall = bpb * OUT_BYTES / (CEIL_GBS * 1e9) * 1e3
    out["bound"] = dict(
        B_per_B=bpb, GBs=gbs, share_of_ceiling=round(gbs / CEIL_GBS, 3),
        min_wall_ms_at_this_traffic=round(min_wall, 1),
        max_output_GBs_at_this_traffic=round(CEIL_GBS / bpb, 2),
        affordable_B_per_B_at_10GBs=round(CEIL_GBS * 1e9 * TARGET_MS / 1e3 / OUT_BYTES, 3),
        affordable_B_per_B_at_10GBs_85pct=round(0.85 * CEIL_GBS * 1e9 * TARGET_MS / 1e3 / OUT_BYTES, 3),
    )
    # ---- floor: fresh pages (micro, same bundle) + input read twice ----
    micro = {}
    for d in R:
        if d.get("phase") == "imc" and d["cell"].startswith("micro-w10-shared-fresh"):
            c = d["counts"]
            pages = d["result"]["map_pages"]          # 4 KiB pages mapped (204,777 for the x4-sized micro)
            micro.setdefault(d["cell"], []).append((c["uncore_imc/data_reads/"] * MIB / pages,
                                                    c["uncore_imc/data_writes/"] * MIB / pages))
    fresh = {k: (round(med([a for a, _ in v]) / 1024, 3), round(med([b for _, b in v]) / 1024, 3))
             for k, v in micro.items()}
    fr = fresh.get("micro-w10-shared-fresh-p4500") or (1.06, 4.12)   # KiB read, write per 4 KiB page
    floor_r = fr[0] / 4 + 2 * IN_BYTES / OUT_BYTES
    floor_w = fr[1] / 4
    ind_r, ind_w = rbpb - floor_r, wbpb - floor_w
    out["floor"] = dict(
        fresh_page_KiB_read_write_paced=fr, fresh_cells=fresh,
        input_bytes_x4=IN_BYTES, input_B_per_B_one_pass=round(IN_BYTES / OUT_BYTES, 4),
        floor_read_B_per_B=round(floor_r, 3), floor_write_B_per_B=round(floor_w, 3),
        floor_total_B_per_B=round(floor_r + floor_w, 3),
    )
    out["induced"] = dict(
        read_B_per_B=round(ind_r, 3), write_B_per_B=round(ind_w, 3), total_B_per_B=round(ind_r + ind_w, 3),
        bytes_x4=round((ind_r + ind_w) * OUT_BYTES), bytes_x1=round((ind_r + ind_w) * OUT_BYTES / 4),
        read_KB_per_block=round(ind_r * OUT_BYTES / BLOCKS_X4 / 1e3, 1),
        write_KB_per_block=round(ind_w * OUT_BYTES / BLOCKS_X4 / 1e3, 1),
        read_lines_x1=round(ind_r * OUT_BYTES / 4 / 64), write_lines_x1=round(ind_w * OUT_BYTES / 4 / 64),
        share_of_traffic=round((ind_r + ind_w) / bpb, 3),
    )
    # ---- in-situ core PMU groups ----
    groups = {}
    for d in R:
        if d.get("phase") == "count" and d["cell"] == "insitu-10":
            for k, v in d["counts"].items():
                groups.setdefault(d["group"], {}).setdefault(k, []).append(v)
    pmu = {g: {k: med(v) for k, v in kv.items()} for g, kv in groups.items()}
    cyc = pmu["priv"]["cycles"]
    ghz = cyc / (pmu["priv"]["task-clock"] * 1e6)
    to_x1 = lambda c: round(c / ghz / 1e6 / 4, 2)   # cycles (x4, all threads) -> CPU ms x1
    out["pmu_insitu_10"] = dict(
        ghz=round(ghz, 3), cycles=cyc, cpu_ms_x1=to_x1(cyc),
        user_ms_x1=to_x1(pmu["priv"]["cycles:u"]), kernel_ms_x1=to_x1(pmu["priv"]["cycles:k"]),
        store_buffer_full_ms_x1=to_x1(pmu["stall"]["rs_sb"]),
        stalls_mem_any_ms_x1=to_x1(pmu["stall"]["stall_mem"]),
        stalls_l1d_miss_ms_x1=to_x1(pmu["stall"]["stall_l1d"]),
        store_buffer_full_share=round(pmu["stall"]["rs_sb"] / pmu["stall"]["cycles"], 4),
        stalls_mem_any_share=round(pmu["stall"]["stall_mem"] / pmu["stall"]["cycles"], 4),
        llc_miss_lines_x4=pmu["llc"]["llc_miss"], llc_miss_B_per_B=round(pmu["llc"]["llc_miss"] * 64 / OUT_BYTES, 3),
        offcore_demand_rfo_x4=pmu["llc"]["offcore_rfo"],
        l2_rfo_miss_x4=pmu["rfo"]["l2rq_rfo_miss"], l2_all_rfo_x4=pmu["rfo"]["l2rq_all_rfo"],
        l2_miss_x4=pmu["rfo"]["l2rq_miss"], output_lines_x4=OUT_BYTES // 64,
        dtlb_store_walk_ms_x1=to_x1(pmu["tlb"]["st_walk_active"]),
    )
    os.makedirs(os.path.join(os.path.dirname(__file__), "out"), exist_ok=True)
    path = os.path.join(os.path.dirname(__file__), "out", "l3evict_imc.json")
    with open(path, "w") as f:
        json.dump(out, f, indent=1)
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
