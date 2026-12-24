#!/usr/bin/env python3
"""Independent check of synth/C/b-seed-sys-output-l3-evict.md E1 (`evict-output-paced-clflushopt`).

Checker's own code (it imports nothing from the inventor's scripts). Build-free: Python 3 + numpy, the shared
captures, synth/tools.py, research/cost-map/results/{i9-prices.json,block-costs.tsv} and ONE immutable evidence
bundle read with `git show` (no fetch, no ref change), checked by sha256.

Sections (all printed; JSON in scripts/out/l3evict_check.json):
  1. counts x1 (lines, tiles, demand-zero pages, tape pages: formula and measured num_pages)
  2. the inventor's charged cost and recovered credit, recomputed from the same inputs
  3. the route excess (direct minus stream, i9 v0.5.33 stage counters) split by measured instructions and CPI
  4. the in-situ IMC rows again, plus the 8-thread cell and the fresh-page micro at 1/4/10 workers
  5. flush-range bookkeeping, exhaustive over the 233 x1 Open blocks at their real offsets in the x1 output
     (both destination alignments), the 16 capture blocks with their real per-page output, and 20,000 random
     small slices: every flushed line inside the block's slice, flushed once, CRC'd before it is flushed,
     never inside the overshoot window, and the union equal to every whole line of the slice
  6. pacing as specified (32 lines a tape page): the block-end burst per block, x1 and held-out regime
  7. the checker's charged cost items and the resulting ceiling / realistic / low savings

Usage (repository root):  python3 -I research/explorations/paid-inversion-climb/synth/C/scripts/l3evict_check.py
"""
import hashlib
import io
import json
import os
import random
import statistics
import subprocess
import sys
import tarfile

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.abspath(os.path.join(HERE, *[".."] * 6))
sys.path.insert(0, os.path.abspath(os.path.join(HERE, "..", "..")))
import tools as T  # noqa: E402

sys.path.insert(0, os.path.join(REPO, "research/explorations/paid-inversion-climb/captures"))
from load import blocks as cap_blocks, load as cap_load  # noqa: E402

BLOB = "origin/evidence:contended-first-touch/run-20261223T164557Z.tar.gz"
SHA = "6239a09c05773b1be79e5d9f3012f1d150faa30447ba9a450c0d2fff4f50fed8"
OUT_X4 = 838_800_784
IN_X4 = 4 * 11_854_933
MIB = 2 ** 20
LINE, TILE, PAGE_CODES, FLUSH_PER_PAGE, OVERSHOOT = 64, 32 << 10, 256, 32, 16
NS = 1e-6  # ns -> ms
out = {}


def say(*a):
    print(*a, flush=True)


# ---------------------------------------------------------------- 1. counts
n, m = T.N["n"], T.N["m"]
rows = []
with open(os.path.join(REPO, "research/cost-map/results/block-costs.tsv")) as f:
    hdr = f.readline().rstrip("\n").split("\t")
    for line in f:
        r = dict(zip(hdr, line.rstrip("\n").split("\t")))
        rows.append({k: int(v) if v.lstrip("-").isdigit() else v for k, v in r.items()})
openb = [r for r in rows if r["is_open"] == 1]
assert len(openb) == 233, len(openb)
out_x1 = sum(r["out_bytes"] for r in openb)
pages_meas = sum(r["num_pages"] for r in openb)
counts = dict(
    n=n, m=m, open_out_bytes=out_x1,
    lines=-(-n // LINE), tiles_lo=-(-n // TILE), tiles_hi=-(-n // TILE) + 233,
    dz_pages=-(-n // 4096), tape_pages_formula=-(-2 * m // 512), tape_pages_measured=pages_meas,
    out_bytes_per_tape_page_measured=round(out_x1 / pages_meas, 1),
    lines_per_tape_page_measured=round(out_x1 / pages_meas / LINE, 2),
)
out["counts_x1"] = counts
say("1. counts x1", json.dumps(counts))

# ---------------------------------------------------------------- 2. the inventor's numbers, recomputed
inv_items = {  # (floor, realistic, pessimistic) in ms x1, as the inventor stated them
    "clflushopt": [counts["lines"] * p * NS for p in (0.2, 1.0, 3.0)],
    "pacing_test": [counts["tape_pages_formula"] * 1.0 * NS] * 3,
    "tile_mispredict": [counts["tiles_hi"] * 3.65 * NS] * 3,
    "fault_drain": [counts["dz_pages"] * p * NS for p in (0.0, 10.0, 50.0)],
    "finish_lock": [233 * 100 * NS] * 3,
}
inv_cost = [round(sum(v[i] for v in inv_items.values()), 2) for i in range(3)]
prices = json.load(open(os.path.join(REPO, "research/cost-map/results/i9-prices.json")))
sc = prices["stage_counters_i9"]["default"]
STAGES = ("mtf_rle2", "pass1", "induction", "wiring", "chase_or_walk")
d_st, s_st = sc["10t_direct"]["stages"], sc["10t_stream"]["stages"]
exc_ms_x4 = {s: d_st[s]["ms_x4"]["median"] - s_st[s]["ms_x4"]["median"] for s in STAGES}
excess = sum(exc_ms_x4.values()) / 4
excess_nowire = (sum(exc_ms_x4.values()) - exc_ms_x4["wiring"]) / 4
rec_inv = dict(ceiling=excess, realistic=excess_nowire * 0.835, low=0.5 * 0.707 * excess)
out["inventor_recomputed"] = dict(
    cost_floor_real_pess=inv_cost, route_excess_x1=round(excess, 3), route_excess_no_wiring_x1=round(excess_nowire, 3),
    recovered=dict((k, round(v, 2)) for k, v in rec_inv.items()),
    saving=dict(ceiling=round(excess - inv_cost[0], 2), realistic=round(rec_inv["realistic"] - inv_cost[1], 2),
                low=round(rec_inv["low"] - inv_cost[2], 2)),
)
say("2. inventor recomputed", json.dumps(out["inventor_recomputed"]))

# ---------------------------------------------------------------- 3. route excess: instructions vs CPI
dec = {}
tot = dict(cyc=0.0, ins_part=0.0, cpi_part=0.0, dins=0.0)
for s in STAGES:
    di, dc = d_st[s]["insns_x4_med"], d_st[s]["cycles_x4_med"]
    si, scy = s_st[s]["insns_x4_med"], s_st[s]["cycles_x4_med"]
    ghz = d_st[s]["ghz"]["median"] if isinstance(d_st[s]["ghz"], dict) else d_st[s]["ghz"]
    cpi_s = scy / si
    cpi_part = dc - di * cpi_s                   # cycles the direct route spends above the stream's CPI
    ins_part = (dc - scy) - cpi_part             # = (di - si) * cpi_s: extra instructions at the stream's CPI
    dec[s] = dict(extra_insns_M=round((di - si) / 1e6, 1), extra_insns_pct=round(100 * (di / si - 1), 2),
                  extra_cycles_M=round((dc - scy) / 1e6, 1), ins_part_M=round(ins_part / 1e6, 1),
                  cpi_part_M=round(cpi_part / 1e6, 1), ipc_stream=round(si / scy, 3), ipc_direct=round(di / dc, 3),
                  cpi_part_ms_x1=round(cpi_part / (ghz * 1e9) * 1e3 / 4, 2),
                  ins_part_ms_x1=round(ins_part / (ghz * 1e9) * 1e3 / 4, 2))
    tot["cyc"] += dc - scy
    tot["ins_part"] += ins_part
    tot["cpi_part"] += cpi_part
    tot["dins"] += di - si
cpi_ms = sum(v["cpi_part_ms_x1"] for v in dec.values())
ins_ms = sum(v["ins_part_ms_x1"] for v in dec.values())
one_t = sc["1t"]["stages"]
dec_1t = {s: round(100 * (d_st[s]["insns_x4_med"] / one_t[s]["insns_x4_med"] - 1), 2) for s in STAGES}
out["route_excess_decomposition"] = dict(
    per_stage=dec, extra_cycles_M=round(tot["cyc"] / 1e6, 1), extra_insns_M=round(tot["dins"] / 1e6, 1),
    ins_part_M=round(tot["ins_part"] / 1e6, 1), cpi_part_M=round(tot["cpi_part"] / 1e6, 1),
    cpi_part_ms_x1=round(cpi_ms, 2), ins_part_ms_x1=round(ins_ms, 2),
    cpi_part_without_wiring_ms_x1=round(cpi_ms - dec["wiring"]["cpi_part_ms_x1"], 2),
    direct_10t_vs_1t_extra_insns_pct=dec_1t,
    threads=dict(direct=sc["10t_direct"]["roles"]["worker"]["threads"] + 1,
                 stream_workers=sc["10t_stream"]["roles"]["worker"]["threads"],
                 stream_other=["scanner (Huffman)", "feeder"]),
)
say("3. route excess decomposition", json.dumps(out["route_excess_decomposition"], indent=0))

# ---------------------------------------------------------------- 4. bundle: IMC rows
raw = subprocess.run(["git", "-C", REPO, "show", BLOB], capture_output=True, check=True).stdout
assert hashlib.sha256(raw).hexdigest() == SHA, "bundle sha256 mismatch"
with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
    R = [json.loads(l) for l in tf.extractfile("run-20261223T164557Z/counts.jsonl").read().decode().splitlines()
         if l.strip()]
imc = {}
for d in R:
    if d.get("phase") == "imc":
        c = d["counts"]
        rd, wr = c["uncore_imc/data_reads/"] * MIB, c["uncore_imc/data_writes/"] * MIB
        res = d["result"]
        if d["cell"].startswith("insitu"):
            imc.setdefault(d["cell"], []).append((rd / OUT_X4, wr / OUT_X4, res.get("switches")))
        elif "fresh" in d["cell"] or "populated" in d["cell"]:
            pg = res["map_pages"]
            imc.setdefault(d["cell"], []).append((rd / pg / 1024, wr / pg / 1024, None))
imc_s = {k: dict(read=round(statistics.median(a for a, _, _ in v), 3), write=round(statistics.median(b for _, b, _ in v), 3),
                 switches=[s for _, _, s in v]) for k, v in sorted(imc.items())}
floor_r = imc_s["micro-w10-shared-fresh-p4500"]["read"] / 4 + 2 * IN_X4 / OUT_X4
floor_w = imc_s["micro-w10-shared-fresh-p4500"]["write"] / 4
ind = {}
for cell in ("insitu-10", "insitu-8"):
    r_, w_ = imc_s[cell]["read"], imc_s[cell]["write"]
    ind[cell] = dict(read_KB_block=round((r_ - floor_r) * OUT_X4 / 932 / 1e3, 1),
                     write_KB_block=round((w_ - floor_w) * OUT_X4 / 932 / 1e3, 1),
                     induced_B_per_B=round(r_ + w_ - floor_r - floor_w, 3))
out["imc"] = dict(cells=imc_s, floor_read=round(floor_r, 3), floor_write=round(floor_w, 3), induced=ind)
say("4. IMC", json.dumps(out["imc"], indent=0))


# ---------------------------------------------------------------- 5. flush-range bookkeeping, exhaustive
def emit_flush(base, page_bytes, pace=FLUSH_PER_PAGE, check=True):
    """Replay Program::emit's tile logic with E1's flush schedule on a slice [base, base+len) of absolute
    addresses. page_bytes: output bytes spelled per tape page, in emit order. Returns (flushed line count,
    block-end burst lines, max lines eligible-but-unflushed, per-page flush counts). Asserts the invariants."""
    total = sum(page_bytes)
    lo_line = -(-base // LINE)                    # first whole line (a partial first line is kept)
    hi_line = (base + total) // LINE              # one past the last whole line (a partial last line is kept)
    d = at = 0
    flushed = lo_line
    limit = lo_line
    seen = set() if check else None
    nflush, backlog_max = 0, 0
    for pb in page_bytes:
        d += pb
        if d - at >= TILE:                        # emit: sum = crc(dst[at..d]); at = d
            at = d
            limit = max(limit, (base + at) // LINE)
        k = 0
        while k < pace and flushed < limit:       # E1: up to `pace` lines of [flushed, limit) a tape page
            if check:
                a0, a1 = flushed * LINE, flushed * LINE + LINE
                assert base <= a0 and a1 <= base + total, "line outside the slice"
                assert a1 <= base + at, "line flushed before its CRC"
                assert a1 <= base + d, "line inside the overshoot window"
                assert flushed not in seen, "line flushed twice"
                seen.add(flushed)
            flushed += 1
            k += 1
            nflush += 1
        backlog_max = max(backlog_max, limit - flushed)
    at = d                                        # emit: final CRC of [at, d)
    end_burst = max(0, hi_line - flushed)
    if check:
        for ln in range(flushed, hi_line):
            assert base <= ln * LINE and ln * LINE + LINE <= base + total
            assert ln not in seen
            seen.add(ln)
        assert seen == set(range(lo_line, hi_line)) if hi_line > lo_line else not seen, "union != whole lines"
    return nflush + end_burst, end_burst, backlog_max


def pages_uniform(nbytes, npages):
    q, r = divmod(nbytes, npages)
    return [q + (1 if i < r else 0) for i in range(npages)]


chk = dict(x1_blocks=0, x1_lines=0, capture_blocks=0, random=0)
bursts_x1 = {}
for align in (0, 16):                             # destination base 64-aligned, or glibc mmapped chunk (+16 B)
    off = align
    for r in rows:                                # every block of the x1 stream in file order, tiny ones included
        if r["is_open"] == 1:
            pb = pages_uniform(r["out_bytes"], r["num_pages"])
            lines, burst, _ = emit_flush(off, pb)
            chk["x1_blocks"] += 1
            chk["x1_lines"] += lines
            if align == 16:
                bursts_x1[r["block"]] = (burst, r["out_bytes"], r["num_pages"], r["m"])
        off += r["out_bytes"]
chk["x1_lines"] //= 2
# capture blocks: the real output a tape page (word lengths in tour order, 256 codes a page; 96 segments)
cap_rows = []
for b in cap_blocks():
    B = cap_load(b)
    w = np.asarray(B.wlen, dtype=np.int64)
    mm = len(w)
    segs = np.array_split(np.arange(mm), 96)      # 96 segments, each a chain of pages; the last page partial
    pb = []
    for sg in segs:
        for i in range(0, len(sg), PAGE_CODES):
            pb.append(int(w[sg[i:i + PAGE_CODES]].sum()))
    for align in (0, 16, 48):
        lines, burst, back = emit_flush(align, pb)
        chk["capture_blocks"] += 1
    cap_rows.append(dict(block=f"{b[0]}-b{b[1]}", m=mm, n=int(sum(pb)), pages=len(pb),
                         lines_per_page=round(sum(pb) / len(pb) / LINE, 2), end_burst=burst, backlog_max=back,
                         pages_over_32_lines=int(sum(1 for x in pb if x > 32 * LINE))))
rng = random.Random(4010)
for _ in range(20000):                            # small slices: periodic-like tiny pages, odd alignments
    np_ = rng.randrange(1, 40)
    pb = [rng.choice([0, 1, 7, 63, 64, 65, 2021, 4096, 9000, 40000]) for _ in range(np_)]
    emit_flush(rng.randrange(0, 256), pb)
    chk["random"] += 1
out["bookkeeping_check"] = dict(checked=chk, result="all invariants hold", capture_blocks=cap_rows)
say("5. bookkeeping", json.dumps(chk), "-> all invariants hold")
for c in cap_rows:
    say("   ", json.dumps(c))

# ---------------------------------------------------------------- 6. pacing as specified: block-end bursts
eb = [v[0] for v in bursts_x1.values()]
lpp = [v[1] / v[2] / LINE for v in bursts_x1.values()]
behind = [k for k, v in bursts_x1.items() if v[1] / v[2] / LINE > FLUSH_PER_PAGE]
held_lpp = 256 * (1 / 0.2247) / LINE              # held-out: 4.45 B a visit, 256 codes a full page
pacing = dict(
    end_burst_lines_x1_total=int(sum(eb)), end_burst_lines_median=int(statistics.median(eb)),
    end_burst_lines_max=int(max(eb)), end_burst_share_of_lines=round(sum(eb) / counts["lines"], 4),
    blocks_producing_over_32_lines_a_page=len(behind),
    lines_per_page_median=round(statistics.median(lpp), 2), lines_per_page_max=round(max(lpp), 2),
    held_out_lines_per_full_page=round(held_lpp, 2),
)
out["pacing"] = pacing
say("6. pacing", json.dumps(pacing))

# ---------------------------------------------------------------- 7. checker's charged cost and savings
# Superqueue/drain model for a burst of k dirty-line flushes: 16 outstanding off-core requests a core (Skylake
# client), each held one loaded write round trip RT; a locked RMW (fault handler, State mutex) waits for all.
SQ = 16
RT = dict(floor=60.0, real=120.0, pess=250.0)     # ns a flush round trip under the call's 25 GB/s load (UNKNOWN)
burst_ns = {k: sum(-(-b // SQ) * rt for b in eb) for k, rt in RT.items()}
pages_t = counts["tape_pages_measured"]
items = [
    # what, floor, realistic, pessimistic, class
    ("CLFLUSHOPT issue + writeback occupancy a finished line (0.3 / 1.5 / 6 ns)",
     counts["lines"] * 0.3 * NS, counts["lines"] * 1.5 * NS, counts["lines"] * 6.0 * NS, "UNKNOWN"),
    ("flush-loop exit and pacing test a tape page (0 / 0.5 / 1 mispredict at 3.65 ns + 1 ns)",
     pages_t * 1.0 * NS, pages_t * (1.0 + 0.5 * 3.65) * NS, pages_t * (1.0 + 3.65) * NS, "PRICED"),
    ("tile-end branch, one mispredict a tile", counts["tiles_hi"] * 3.65 * NS, counts["tiles_hi"] * 3.65 * NS,
     counts["tiles_hi"] * 3.65 * NS, "PRICED"),
    ("superqueue occupancy of each 32-line burst delays the speller's own misses (0 / 0.5 / 1.5 RT a page)",
     0.0, pages_t * 0.5 * RT["real"] * NS * 0.25, pages_t * 1.5 * RT["pess"] * NS * 0.25, "UNKNOWN"),
    ("demand-zero fault: the handler's first locked RMW drains outstanding flushes (0 / 20 / 100 ns a fault)",
     0.0, counts["dz_pages"] * 20 * NS, counts["dz_pages"] * 100 * NS, "UNKNOWN"),
    ("block-end burst as specified, drained by the State mutex (SQ 16, RT 60 / 120 / 250 ns)",
     burst_ns["floor"] * NS, burst_ns["real"] * NS, burst_ns["pess"] * NS, "PRICED (model)"),
    ("in-call write-back of the ~21 MB the shipped call leaves in L3 (bandwidth share, 0 / 0.3 / 0.6 ms)",
     0.0, 0.3, 0.6, "UNKNOWN"),
    ("fallback copy paths, feature bit, B5 safe wrapper (program.rs is #![forbid(unsafe_code)])", 0.0, 0.0, 0.0,
     "PRICED"),
]
cost = [round(sum(it[i] for it in items), 2) for i in (1, 2, 3)]
# recovered: the CPI-type part of the route excess only (extra instructions are not displaced scratch)
cpi_all = out["route_excess_decomposition"]["cpi_part_ms_x1"]
attr = dict(ceiling=1.0, real=0.5, low=0.25)      # share of the CPI-type excess caused by output displacement
rem = dict(ceiling=1.0, real=0.835, low=0.707)    # inventor's model removal fractions (QLRU-A, SRRIP)
recov = {k: round(cpi_all * attr[k] * rem[k], 2) for k in attr}
sav = dict(ceiling=round(recov["ceiling"] - cost[0], 2), realistic=round(recov["real"] - cost[1], 2),
           low=round(recov["low"] - cost[2], 2))
out["checker_cost_items_ms_x1"] = [dict(what=w, floor=round(a, 3), realistic=round(b, 3), pessimistic=round(c, 3),
                                        cls=k) for w, a, b, c, k in items]
out["checker_cost_ms_x1"] = dict(floor=cost[0], realistic=cost[1], pessimistic=cost[2])
out["checker_recovered_ms_x1"] = dict(cpi_type_route_excess=cpi_all, attribution=attr, removed=rem, recovered=recov)
out["checker_saving_ms_x1"] = dict(sav, bar=T.BAR_MS)
say("7. checker cost", json.dumps(out["checker_cost_ms_x1"]), "recovered", json.dumps(recov),
    "saving", json.dumps(sav))
for it in out["checker_cost_items_ms_x1"]:
    say("   ", json.dumps(it))

# ---------------------------------------------------------------- 8. an independent price for added L3-capacity traffic
# research/explorations/worker-resident-decode/i9/READBACK.md (L194; i9, ten workers, Wikidata x4, pin 4e8c3977):
# res:2 (two reused per-worker arenas) against res:0 (arena off) differ only in footprint: IMC 2.42-2.61 against
# 1.76-1.84 B/B, LLC misses 37-40 against 27-28 a KB, instructions a byte equal within 0.02, and res:0 is 0.6-2%
# faster. lent/none CPU a call is 1,039 ms at ten workers. Transfer assumption (UNKNOWN): the wall share equals the
# CPU share at fixed workers, and capacity traffic on the lent route costs what it costs on the direct route.
d_bb = (2.42 - 1.84, 2.61 - 1.76)
cost_x1 = (0.006 * 1039 / 4, 0.02 * 1039 / 4)
price = (cost_x1[0] / d_bb[1], cost_x1[1] / d_bb[0])          # ms x1 per B/B of added traffic, low / high
gm = (price[0] * price[1]) ** 0.5
induced_bb = out["imc"]["induced"]["insitu-10"]["induced_B_per_B"]
removed_bb = {"all induced is output-caused capacity traffic (sim f=1.0, removed 0.828)": 0.828 * induced_bb,
              "half of it is (sim f=0.5, removed 0.463)": 0.463 * induced_bb}
l194 = dict(added_B_per_B=[round(x, 2) for x in d_bb], cost_ms_x1=[round(x, 2) for x in cost_x1],
            price_ms_x1_per_B_per_B=[round(x, 2) for x in price], price_geomean=round(gm, 2),
            credit_ms_x1={k: dict(removed_B_per_B=round(v, 3), low=round(v * price[0], 1), central=round(v * gm, 1),
                                  high=round(v * price[1], 1)) for k, v in removed_bb.items()})
out["l194_capacity_traffic_price"] = l194
say("8. L194 price of capacity traffic", json.dumps(l194))

# ---------------------------------------------------------------- 9. the in-situ 10- against 8-thread contrast
agg = {}
for d in R:
    c = d.get("cell")
    if c in ("insitu-10", "insitu-8"):
        a = agg.setdefault(c, dict(cu=[], ck=[], ut=[], st=[], call=[], sw=[]))
        if d.get("phase") == "count" and d.get("counts") and "cycles:u" in d["counts"]:
            a["cu"].append(d["counts"]["cycles:u"] / 1e6)
            a["ck"].append(d["counts"]["cycles:k"] / 1e6)
        if d.get("phase") == "time":
            a["ut"].append(d["result"]["ut_us"] / 1e3)
            a["st"].append(d["result"]["st_us"] / 1e3)
            a["call"].append(d["result"]["call_us"] / 1e3)
            a["sw"].append(d["result"]["switches"])
med = {c: {k: round(statistics.median(v), 1) for k, v in a.items()} for c, a in agg.items()}
contrast = dict(medians_x4=med,
                user_cycles_10_minus_8_M_x4=round(med["insitu-10"]["cu"] - med["insitu-8"]["cu"], 1),
                user_cycles_10_minus_8_ms_x1_at_4p9GHz=round((med["insitu-10"]["cu"] - med["insitu-8"]["cu"]) / 4.9 / 4, 2),
                user_time_10_minus_8_ms_x1=round((med["insitu-10"]["ut"] - med["insitu-8"]["ut"]) / 4, 2),
                route_excess_cycles_M_x4=out["route_excess_decomposition"]["extra_cycles_M"],
                induced_read_KB_block={c: out["imc"]["induced"][c]["read_KB_block"] for c in ("insitu-10", "insitu-8")})
out["insitu_10_vs_8"] = contrast
say("9. in-situ 10 vs 8 threads", json.dumps(contrast))

os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
with open(os.path.join(HERE, "out", "l3evict_check.json"), "w") as f:
    json.dump(out, f, indent=1)
