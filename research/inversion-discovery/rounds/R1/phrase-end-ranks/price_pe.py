"""phrase-end-ranks: charged lower bounds per family, x1 ms (233 Wikidata blocks), from pe12*.jsonl counts.

Scaling: per-byte counts by the n ratio, per-copy counts by the z ratio (24 blocks = samples S1 + S2).
Prices (10T, ns) and where they come from:
  NAV   0.7360 per stepped byte  runs.affinePsi.move consumer screen, construction FREE, service conditional
                                 (research/composition-probes/decoder-algebra/README.md:289; needs <= 0.3661 ns/lookup)
  SEL_L 1.33  per crossing select, optimistic: one MLP L2 gather (i9-prices atlas rand_hop_mlp_open_l2)
  SEL_M 5.2   per crossing select, measured rank op (rank_wavefront_op)
  PROBE 1.33  row->time table probe, optimistic L2 (rand_hop_mlp_open_l2); the table is n entries (3.6 MB/block)
  LOG   0.214 per held position row/time log write (wire_row)
  COPY  1.02 + 0.017/B (word_copy_le64_avx2, word_copy_chunk32_byte); HOP 1.433 pf / 1.605 direct (holes.py)
  settle pf 14.50 (0.24 x spell_settle 60.427); direct rle1 3.63 + crc 12.75 + first touch 41.34
Budgets: Links->Output constructor ceiling 58.10 pf / 83.32 direct (map/census-text oracle_value.md, measured z);
Runs->Output bar budget 180.85 pf / 260.99 direct, 10 GB/s cap 119.16 / 90.72 (map/prices.md s2).
"""
import json

X1 = dict(n=209_697_662, z=5_824_154, r=15_141_602, m=26_567_581)
rows = [json.loads(l) for f in ("pe12.jsonl", "pe12b.jsonl") for l in open(f)]
S = lambda f: sum(f(d) for d in rows)
n, z = S(lambda d: d["n"]), S(lambda d: d["z"])
kn, kz = X1["n"] / n, X1["z"] / z
NAV, SEL_L, SEL_M, PROBE, LOG, COPY, CHUNK = 0.7360, 1.33, 5.2, 1.33, 0.214, 1.02, 0.017
HOP = dict(pf=1.433, direct=1.605)
SETTLE = dict(pf=14.50, direct=3.63 + 12.75 + 41.34)
CEIL = dict(pf=58.10, direct=83.32)
RUNS = dict(pf=180.85, direct=260.99)
CAP = dict(pf=119.16, direct=90.72)
ms = lambda cnt, ns: cnt * ns / 1e6

cx = lambda k: S(lambda d: d["cross"][k])
cross_x1 = cx("total") * kz
forced_x1 = cx("lower_HT") * kz
wc_x1 = S(lambda d: d["walk_cross_union"]) * kn
wf_x1 = S(lambda d: d["walk_full_union"]) * kn
copies_x1 = S(lambda d: d["copies"]) * kz
print(f"24 blocks: n {n:,} z {z:,}; scale kn {kn:.3f} kz {kz:.3f}")
print(f"x1: crossings {cross_x1/1e6:.2f}M, forced {forced_x1/1e6:.2f}M; walk for crossing source rows {wc_x1/1e6:.1f}M B "
      f"({wc_x1/X1['n']:.3f} n), full source paths {wf_x1/1e6:.1f}M B ({wf_x1/X1['n']:.3f} n)")
out = []


def row(fam, frame, mode, parts, budget):
    tot = sum(v for _, v in parts)
    out.append((fam, frame, mode, tot, budget, parts))


for mode in ("pf", "direct"):
    # F1a: pair arithmetic on LZ77-length copies, LZ77 parse and crossing positions FREE (oracle), source rows walked
    row("F1a pair arithmetic, oracle parse + free crossing detection (constructor only)", "Links->Output ceiling", mode,
        [("walk to source rows at crossings W_cross x NAV", ms(wc_x1, NAV)), ("forced crossings x SEL_L", ms(forced_x1, SEL_L))],
        CEIL[mode])
    row("F1a' same, decoder detects crossings (walks whole source paths)", "Links->Output ceiling", mode,
        [("walk W_full x NAV", ms(wf_x1, NAV)), ("crossings x SEL_L", ms(cross_x1, SEL_L))], CEIL[mode])
    row("F1a'' whole decoder from runs, decoder detects crossings", "Runs->Output", mode,
        [("walk W_full x NAV", ms(wf_x1, NAV)), ("crossings x SEL_L", ms(cross_x1, SEL_L)),
         ("copies (hop + le64) + bytes", ms(copies_x1, HOP[mode] + COPY) + ms(X1["n"], CHUNK)),
         ("source probe per copy", ms(copies_x1, PROBE)), ("settle", SETTLE[mode])], RUNS[mode])
    # F1b: self-consistent zero-crossing decoder (no oracle), start+end held variant
    sc = lambda k: S(lambda d: d["zero_cross_selfconsistent"]["start_and_end_held"][k])
    steps_x1 = sc("steps") * kn
    sc_cop_x1 = sc("copies") * kz
    sc_cb_x1 = sc("copied") * kn
    held_x1 = steps_x1 + sc_cop_x1
    row("F1b self-consistent zero-crossing decoder (twin range detection FREE)", "Runs->Output", mode,
        [("stepped bytes x NAV", ms(steps_x1, NAV)), ("copies (le64 + L2 source gather) + bytes", ms(sc_cop_x1, COPY + SEL_L) + ms(sc_cb_x1, CHUNK)),
         ("row->time scatter + neighbour probe per held position", ms(held_x1, PROBE)),
         ("time->row log per held position", ms(held_x1, LOG)), ("source-end lookup per copy", ms(sc_cop_x1, SEL_L)),
         ("settle", SETTLE[mode])], RUNS[mode])
    # F2: context identification: >= l + 1 context symbols per phrase, each one navigation step
    row("F2 end row identified from decoded context (>= n + z symbol steps)", "Links->Output ceiling", mode,
        [("(n + z) x NAV", ms(X1["n"] + X1["z"], NAV))], CEIL[mode])
    row("F2' same as a whole decoder", "Runs->Output", mode,
        [("(n + z) x NAV", ms(X1["n"] + X1["z"], NAV)), ("copies", ms(X1["z"], HOP[mode] + COPY) + ms(X1["n"], CHUNK)),
         ("settle", SETTLE[mode])], RUNS[mode])

# ---- F1c (cut-sourced, walks source paths) and F1d (ISA propagation through copies, IPC), from f1c24.jsonl
f1 = [json.loads(l) for l in open("f1c24.jsonl")]
F = lambda k: sum(d[k] for d in f1)
c_cop = F("copies") * kz
c_x = F("crossings") * kz
c_walk = F("walk_union") * kn
c_bytes = F("copied") * kn
RUNS_ = X1["r"]
L3G = 4.45  # rand_hop_mlp_open_l3, R-stream start gather per copy
ST_A = 8 * 0.017  # 4 B read + 4 B write per position at word_copy_chunk32_byte (hot, CONDITIONAL cache-resident)
ST_B = 4 * 0.3035 + 4 * 0.6196  # seq_read_dram_byte / seq_write_dram_byte 10T core prices (i9p:4881, 4889)
ST_C = 4 * 0.0475 + 4 * 0.0596  # same at 1T rates (optimistic under 10T load)
TABLE = RUNS_ * 0.86 / 1e6  # run/piece table from runs, optimistic analog pass1_thin_run 10T (labelled)
print(f"F1c/F1d parse (24 blocks -> x1): copies {c_cop/1e6:.2f}M ({F('copies')/z:.3f} z), crossings {c_x/1e6:.2f}M "
      f"({F('crossings')/F('copies'):.2f}/copy), walk union {c_walk/X1['n']:.3f} n; dependent events (crossings + copies) "
      f"per L-run {(c_x + c_cop)/RUNS_:.2f} (Open 1.64-1.93, leap bar < 1)")
for mode in ("pf", "direct"):
    row("F1c cut-sourced pair arithmetic, walks source paths (logs walked rows for reuse)", "Runs->Output", mode,
        [("walk union x NAV", ms(c_walk, NAV)), ("walked-row log x LOG", ms(c_walk, LOG)), ("crossing psi steps x NAV", ms(c_x, NAV)),
         ("copies (hop + le64 + held-row search + log)", ms(c_cop, HOP[mode] + COPY + PROBE + LOG)), ("bytes", ms(X1["n"], CHUNK)),
         ("settle", SETTLE[mode])], RUNS[mode])
    for tag, stp in (("A cache-resident state (CONDITIONAL)", ST_A), ("C DRAM state at 1T rates", ST_C), ("B DRAM state at 10T core prices", ST_B)):
        row(f"F1d IPC, state {tag}", "Runs->Output", mode,
            [("ISA state stream 8 B/position", ms(c_bytes, stp)), ("crossing psi steps x NAV", ms(c_x, NAV)),
             ("copies (held search + R-stream L3 start + T source hop + le64 + log)", ms(c_cop, PROBE + L3G + HOP[mode] + COPY + LOG)),
             ("bytes", ms(X1["n"], CHUNK)), ("run/piece table (analog)", TABLE), ("settle", SETTLE[mode])], RUNS[mode])
    row("F1d IPC, state A, vs 10 GB/s cap", "Runs->Output cap", mode,
        [("as F1d-A", sum(v for _, v in out[-3][5]))], CAP[mode])

print()
print(f"| family | frame | mode | charged ms x1 | budget | verdict | parts |")
print("|---|---|---|---:|---:|---|---|")
for fam, frame, mode, tot, bud, parts in out:
    v = "excluded" if tot > bud else "NOT excluded"
    pp = "; ".join(f"{k} {v_:.1f}" for k, v_ in parts)
    print(f"| {fam} | {frame} | {mode} | {tot:.1f} | {bud:.2f} | {v} (margin {tot - bud:+.1f}) | {pp} |")
json.dump([dict(family=f, frame=fr, mode=m, charged=round(t, 2), budget=b, parts={k: round(v, 2) for k, v in p})
           for f, fr, m, t, b, p in out], open("priced.json", "w"), indent=1)
