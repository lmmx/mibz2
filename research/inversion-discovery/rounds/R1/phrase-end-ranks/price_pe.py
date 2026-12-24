"""phrase-end-ranks: charged costs per family, ms x1 (233 Wikidata blocks), from the 24-block counts.

Inputs: pe12.jsonl + pe12b.jsonl (pe_counts.py), f1c24.jsonl (pe_f1c.py). Scaling to x1: per-byte counts by the
n ratio, per-copy counts by the z ratio, retained-visit counts by the m ratio. x1 constants: map/prices.md s1.
Prices (10T ns; map/prices.md s0/s3/s4 = i9-prices.json atlas_primitives, i9-floors.json):
  NAV_SCREEN 0.7360 per decoded byte: runs.affinePsi.move consumer screen, 32 concurrent segments, construction
             given away, "STOP under service transfer" (needs service < 0.3661 ns/lookup; fastest measured scalar
             chase 0.45 on a smaller hot table) -- research/composition-probes/decoder-algebra/README.md:284-295
  NAV_FLOOR  0.933 per row: chase floor 10T (map/prices.md s3, i9f)       CHASE_STAGE 1.433 pf / 1.605 direct
  L2 1.33 rand_hop_mlp_open_l2 (32-256 KiB, i9p:4961)    L3 4.45 rand_hop_mlp_open_l3 (> 256 KiB, i9p:4968)
  DEP_L2 3.91 rand_hop_l2_128k 10T (i9p:4912)   DEP_L3 21.27 / 24.55 rand_hop_l3_1m / 2m 10T (i9p:4919-4926)
  RANKOP 5.2 rank_wavefront_op      LE64 1.02 word_copy_le64_avx2     CHUNK 0.017/B word_copy_chunk32_byte (hot)
  WIRE 0.214 wire_row               DRAM read 0.3035/B, write 0.6196/B 10T core (i9p:4881, 4889)
  TABLE 0.86 per run: pass1_thin_run 10T (i9p, analog for a per-run table pass from runs; labelled)
  settle pf 14.50; direct 16.38 + first touch 41.34 (map/prices.md s0)
Budgets (map/prices.md s2, map/census-text oracle_value.md): constructor ceiling (Links->Output copy oracle,
measured z) 58.10 pf / 83.32 direct; Runs->Output bar 180.85 / 260.99, 10 GB/s cap 119.16 / 90.72;
Tour->Output bar 52.53 / 117.25 (no 10 GB/s cap exists for Tour->Output in either mode).
"""
import json

X1 = dict(n=209_697_662, z=5_824_154, r=15_141_602, m=26_567_581)
rows = [json.loads(l) for f in ("pe12.jsonl", "pe12b.jsonl") for l in open(f)]
S = lambda f: sum(f(d) for d in rows)
n24, z24, m24 = S(lambda d: d["n"]), S(lambda d: d["z"]), S(lambda d: d["m"])
kn, kz, km = X1["n"] / n24, X1["z"] / z24, X1["m"] / m24
G = lambda k: S(lambda d: d[k])
C = lambda k: S(lambda d: d["cross"][k])
c = dict(
    cross=C("total") * kz, forced=C("lower_HT") * kz,
    Wf=G("walk_cross_union") * kn, Wf_R=G("walk_cross_union_R") * km,
    W2=G("walk_cross_2sided") * kn, W2_R=G("walk_cross_2sided_R") * km,
    Wsrc=G("src_interval_union") * kn, Wfull=G("walk_full_union") * kn, Wfull_R=G("walk_full_union_R") * km,
)
f1 = [json.loads(l) for l in open("f1c24.jsonl")]
F = lambda k: sum(d[k] for d in f1)
c.update(f1c_copies=F("copies") * kz, f1c_cross=F("crossings") * kz, f1c_walk=F("walk_union") * kn)
sc = lambda k: S(lambda d: d["zero_cross_selfconsistent"]["start_and_end_held"][k])
c.update(sc_steps=sc("steps") * kn, sc_copies=sc("copies") * kz, sc_copied=sc("copied") * kn)
N, Z, M, R = X1["n"], X1["z"], X1["m"], X1["r"]
ms = lambda cnt, ns: cnt * ns / 1e6
print(f"24 blocks: n {n24:,} z {z24:,} m {m24:,}; scale kn {kn:.3f} kz {kz:.3f} km {km:.3f}")
for k, v in c.items():
    base = N if k in ("Wf", "W2", "Wsrc", "Wfull", "f1c_walk", "sc_steps", "sc_copied") else (M if k.endswith("_R") else Z)
    print(f"  {k:12s} {v/1e6:8.2f}M  = {v/base:.4f} {'n' if base == N else 'm' if base == M else 'z'}")

NS, NF, L2, L3, D2, D3, D3b, RK = 0.7360, 0.933, 1.33, 4.45, 3.91, 21.27, 24.55, 5.2
LE64, CH, WIRE, TAB = 1.02, 0.017, 0.214, 0.86
HOP = dict(pf=1.433, direct=1.605)
SET = dict(pf=14.50, direct=16.38 + 41.34)
CEIL = dict(pf=58.10, direct=83.32)
BAR = dict(pf=180.85, direct=260.99)
CAP = dict(pf=119.16, direct=90.72)
SLEN = ms(Z, L2)  # minimal conceivable (S, Len) acquisition: one L2 access per phrase (no known mechanism)
table_ms = ms(R, TAB)
out = []


def add(fam, frame, mode, parts, budget, note=""):
    tot = sum(v for _, v in parts)
    out.append(dict(family=fam, frame=frame, mode=mode, charged=round(tot, 1), budget=budget,
                    margin=round(tot - budget, 1), excluded=tot > budget, note=note,
                    parts={k: round(v, 1) for k, v in parts}))


for mode in ("pf", "direct"):
    ce, hop = CEIL[mode], HOP[mode]
    # ---------------- F1a: arithmetic resume, constructor of (E) only, (S, Len) from an oracle -------------
    for tag, W, nav in (("forward walks, free detection, screen nav", c["Wf"], NS),
                        ("two-sided walks, free detection, screen nav", c["W2"], NS),
                        ("two-sided walks, free detection, chase-floor nav", c["W2"], NF),
                        ("two-sided walks, free detection, L3 MLP nav", c["W2"], L3),
                        ("decoder-side detection (rows on all source intervals), screen nav", c["Wsrc"], NS)):
        for stag, sel in (("L2 select", L2), ("L3 select", L3)):
            add(f"F1a {tag}, {stag}", "constructor (Links->Output)", mode,
                [("walk x nav", ms(W, nav)), ("forced crossings x select", ms(c["forced"], sel))], ce)
    add("F1a two-sided walks, free detection, Open chase-stage nav, L2 select", "constructor (Links->Output)", mode,
        [("walk x nav", ms(c["W2"], hop)), ("forced crossings x select", ms(c["forced"], L2))], ce)
    for ntag, nav in (("screen nav (STOP)", NS), ("chase-floor nav", NF)):
        add(f"F1a FULL two-sided walks + psi/LF move tables + minimal (S, Len), free detection, {ntag}, L2 select",
            "constructor (Links->Output)", mode,
            [("walk x nav", ms(c["W2"], nav)), ("forced crossings x L2 select", ms(c["forced"], L2)),
             ("psi + LF move tables from runs (2 x r x analog)", 2 * table_ms), ("(S, Len) minimal: 1 L2 access / phrase", SLEN)], ce)
    # F1a-IPC: rows of every source interval derived by gap arithmetic (state >= 3 B/position), oracle parse
    for stag, sel, fetch, st, sn in (("all-L2 + hot state (CONDITIONAL, contradicted by working set)", L2, L2, CH, "hot"),
                                     ("L3 + hot state", L3, L3, CH, "hot"),
                                     ("L3 + DRAM state", L3, L3, None, "dram")):
        state = ms(N * 3, st) + ms(c["Wsrc"] * 3, st) if st else ms(N * 3, 0.3035) + ms(c["Wsrc"] * 3, 0.6196)
        add(f"F1a-IPC {stag}", "constructor (Links->Output)", mode,
            [("state read 3 B x n + write 3 B x Wsrc", state), ("forced crossings x select", ms(c["forced"], sel)),
             ("source fetch per phrase", ms(Z, fetch)), ("run/select tables (analog)", table_ms),
             ("(S, Len) minimal: 1 L2 access / phrase", SLEN)], ce)
    # F1a-Links: source rows by pi_R walks over the Links (forward only; pi_R lands on retained visits only)
    add("F1a-Links forward pi_R walks, L2 select (dominance check)", "constructor (Links->Output)", mode,
        [("pi_R hops >= |U & R|", ms(c["Wf_R"], hop)), ("forced crossings x L2 select", ms(c["forced"], L2))], ce,
        note=f"full chase = {ms(M, hop):.1f}")
    add("F1a-Links two-sided (needs LF-first-return = inverse of pi_R)", "constructor (Links->Output)", mode,
        [("hops >= |U2 & R|", ms(c["W2_R"], hop)), ("forced x L2 select", ms(c["forced"], L2)),
         ("invert pi_R: m scatter writes x L2", ms(M, L2))], ce, note=f"full chase = {ms(M, hop):.1f}")
    # ---------------- whole decoders from runs (Runs->Output) ----------------
    bar = BAR[mode]
    fixed = [("bytes x chunk", ms(N, CH)), ("settle", SET[mode]), ("run/select tables (analog)", table_ms)]
    # F1b: self-consistent zero-crossing parse (twin-range detection FREE)
    held = c["sc_steps"] + c["sc_copies"]
    add("F1b self-consistent zero-crossing decoder (free twin-range detection)", "Runs->Output", mode,
        [("stepped bytes x screen nav", ms(c["sc_steps"], NS)), ("copies x (le64 + L2 gather)", ms(c["sc_copies"], LE64 + L2)),
         ("row->time scatter per held position x L2", ms(held, L2)), ("time->row log x wire", ms(held, WIRE)),
         ("source-end lookup per copy x L2", ms(c["sc_copies"], L2))] + fixed, bar)
    # F1c: self-discovering, sources at held cut rows, source paths walked (one dependent chain per block)
    steps = c["f1c_walk"] + c["f1c_cross"]
    for ntag, nav in (("screen nav (STOP)", NS), ("chase-floor nav", NF), ("Open chase-stage nav", hop),
                      ("single chain, L2 dependent hop (table <= 256 KiB, contradicted)", D2), ("L3 MLP nav (>= 3 blocks/thread)", L3)):
        add(f"F1c self-discovering walk decoder, {ntag}", "Runs->Output", mode,
            [("walk union + crossings x nav", ms(steps, nav)), ("walked-row log x wire", ms(c["f1c_walk"], WIRE)),
             ("copies x (le64 + L2 held search + wire)", ms(c["f1c_copies"], LE64 + L2 + WIRE))] + fixed, bar)
    nonnav = ms(c["f1c_walk"], WIRE) + ms(c["f1c_copies"], LE64 + L2 + WIRE) + sum(v for _, v in fixed)
    for o in out[-5:]:
        o["note"] = f"break-even nav = {(bar - nonnav) / steps * 1e6:.3f} ns/step"
    # F1d: self-discovering IPC (rows propagated by gap arithmetic, >= 3 B/position state), per-copy dependent accesses
    acc = 2 + c["f1c_cross"] / c["f1c_copies"]  # held search + source fetch + crossings, per copy
    xc = acc - 2  # crossings per copy
    for atag, per in (("all-L2 MLP + hot state (contradicted twice)", lambda: acc * L2),
                      ("all-L2 dependent chain + hot state (residency contradicted)", lambda: acc * D2),
                      ("residency-consistent MLP (search L2, fetch+crossings L3) + hot state",
                       lambda: 2 * L2 + (1 + xc) * L3),
                      ("dependent chain (search L2, fetch L3 2m, crossings L3 1m) + hot state",
                       lambda: 2 * D2 + D3b + xc * D3)):
        add(f"F1d self-discovering IPC, {atag}", "Runs->Output", mode,
            [("per-copy dependent accesses", ms(c["f1c_copies"], per())), ("state 3 B r + 3 B w per position, hot", ms(N * 6, CH)),
             ("copies x le64", ms(c["f1c_copies"], LE64))] + fixed, bar)
    add("F1d self-discovering IPC, residency-consistent MLP, DRAM state", "Runs->Output", mode,
        [("per-copy accesses", ms(c["f1c_copies"], 2 * L2 + (1 + xc) * L3)),
         ("state 3 B r x 0.3035 + 3 B w x 0.6196", ms(N * 3, 0.3035) + ms(N * 3, 0.6196)),
         ("copies x le64", ms(c["f1c_copies"], LE64))] + fixed, bar)
    # F2: end row identified from decoded context: >= n + z backward-search steps (Lemma K)
    add("F2 context identification, screen nav (STOP)", "constructor (Links->Output)", mode, [("(n + z) x screen", ms(N + Z, NS))], ce)
    add("F2' context identification whole decoder, chase-floor nav", "Runs->Output", mode,
        [("(n + z) x chase floor", ms(N + Z, NF)), ("copies x (hop + le64)", ms(Z, hop + LE64))] + fixed, bar)
    # reduction target: full chase + retained-class ends => (E) free; residual (S, Len) budget
    chase = ms(M, hop)
    out.append(dict(family="REDUCTION full chase + retained-class ends: residual for (S, Len)", frame="constructor",
                    mode=mode, charged=round(chase, 1), budget=ce, margin=round(chase - ce, 1), excluded=False,
                    note=f"(S, Len) for 0.956 z phrases must cost <= {ce - chase:.1f} ms = "
                         f"{(ce - chase) / (0.956 * Z) * 1e6:.2f} ns/phrase", parts={"full chase m x hop": round(chase, 1)}))

# ---------------- 10 GB/s: Links->Output cap 28.92 pf (none in direct; map/prices.md s2) ----------------
copies_body = ms(Z, HOP["pf"] + LE64) + ms(N, CH)
cap_con = 28.92 - copies_body
print(f"\n10 GB/s constructor cap (pf) = Links->Output cap 28.92 - copy body {copies_body:.2f} = {cap_con:.2f} ms "
      f"= {cap_con / Z * 1e6:.2f} ns/phrase; direct: Links->Output has no 10 GB/s cap")
for tag, v in (("forced crossings x L2 MLP (1.33): any chase-free arithmetic resume", ms(c["forced"], L2)),
               ("forced crossings x L1 MLP (0.67, needs run structure <= 32 KiB: contradicted, >= 260 KB/block)", ms(c["forced"], 0.67)),
               ("IPC state instead of lookups: 6 B/position x hot 0.017", ms(N * 6, CH)),
               ("full chase m x 1.433 (any chase-including constructor)", ms(M, HOP["pf"]))):
    print(f"  {tag}: {v:.1f} ms -> {'excluded' if v > cap_con else 'NOT excluded'} vs {cap_con:.2f}")
    out.append(dict(family=f"10GB/s: {tag}", frame="constructor cap (Links->Output 10 GB/s)", mode="pf",
                    charged=round(v, 1), budget=round(cap_con, 2), margin=round(v - cap_con, 1),
                    excluded=v > cap_con, note="", parts={}))

print()
print("| family | frame | mode | charged | budget | margin | verdict | parts | note |")
print("|---|---|---|---:|---:|---:|---|---|---|")
for o in out:
    v = "excluded" if o["excluded"] else "NOT excluded"
    pp = "; ".join(f"{k} {v_}" for k, v_ in o["parts"].items())
    print(f"| {o['family']} | {o['frame']} | {o['mode']} | {o['charged']} | {o['budget']} | {o['margin']:+} | {v} | {pp} | {o['note']} |")
json.dump(dict(counts_x1={k: round(v) for k, v in c.items()}, rows=out), open("priced.json", "w"), indent=1)
