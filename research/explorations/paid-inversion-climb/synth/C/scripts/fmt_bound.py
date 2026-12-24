"""feed-w-format: bound on work the bzip2 format's invariants let the direct route skip or batch.

Usage (from this directory):  python3 fmt_bound.py
Inputs: callgrind outputs /home/user/scratch/pic/calib/cg-b{1,51,379}.out (base arm, pin 10ffe9de12b6,
captures/callgrind.md), captures x1-b1/b51/b379 (captures/load.py), prices from vocab/prices.md and
map/prices.md (constants below, each cited). Callgrind is used only for per-unit work ratios; every time
figure below is counts x a cited price, or is labelled SCREEN (ratio of instructions inside one priced
stage, an assumption, not a measurement).  Also runs the exhaustive MTF check behind fmt-injective-cert.
Writes out/fmt_bound.json.
"""
import itertools, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "..", "..", "..", "captures"))
import fmt_cg_lines as F
from load import load

BLOCKS = (1, 51, 379)
RANGES = {  # name -> list of "file:lo-hi" (suffix-matched by fmt_cg_lines)
    "records_injective": ["src/open.rs:446-452"],
    "rle_swar_inline": ["open/interval_rle.rs:97-111"],
    "rle_scan_long": ["open/interval_rle.rs:114-153"],
    "rle_edited_length": ["open/interval_rle.rs:154-710"],
    "seal_meta_lines": ["open/endpoint/out_scratch_flat.rs:738-740", "open/endpoint/out_scratch_flat.rs:747-778",
                        "open/endpoint/out_scratch_flat.rs:832-851"],
    "seal_loop_lines": ["open/endpoint/out_scratch_flat.rs:722-866"],
    "arena_ret_start": ["open/endpoint/out_scratch_flat.rs:565-575", "open/endpoint/out_scratch_flat.rs:585-594",
                        "open/endpoint/out_scratch_flat.rs:601-606"],
    "wire_aa_lines": ["src/open.rs:2152-2164"],
}
# x1 counts (task statement) and prices (vocab/prices.md, map/prices.md, map/code.md)
X1 = dict(n=209_697_662, runs=16_320_934, m=26_567_581, bands=827_858, out=209_691_304)
P = dict(rle1_stage_ms=3.628,          # map/prices.md stage table, rle1 0.0173 ns/B (edited_length on direct)
         seal_stage_ms=10.766,         # stage table (STALE, VM share)
         seal_band_ns=9.3,             # W00 seed-words elim_seal_band (direct)
         wire_gap_cap_ms=5.5,          # map/code.md section 13 finding 7 (whole direct-vs-stream wiring gap)
         crc_stage_ms=12.752,          # stage table crc 0.0608 ns/B
         crc_emit_ns_per_B=0.043,      # vocab/prices.md correction: tile CRC inside emit
         crc_floor_cyc_per_B=0.078,    # L272 sparse fold port model (shipped fold 0.188)
         ghz=4.881, mispredict_ns=3.65, magic_ms=3.60)

def records(L):
    out, i = [], 0
    while i < len(L):
        j = i
        while j < len(L) and L[j] == L[i]:
            j += 1
        r = j - i
        while r > 0:
            w = min(r, 127); out.append((L[i] << 8) | w); r -= w
        i = j
    return out

def records_injective(recs):
    return not any(((a ^ b) < 0x100) and ((a & 0xFF) != 127) for a, b in zip(recs, recs[1:]))

def mtf_exhaustive(maxk=5, maxlen=7, cap=3):
    """Every MTF index sequence over a distinct list of size k (index 0 = repeat front, as RUNA/RUNB
    zero runs do) decodes to a byte string whose cap-split runs satisfy records_injective."""
    checked = 0
    for k in range(1, maxk + 1):
        for ln in range(1, maxlen + 1):
            for seq in itertools.product(range(k), repeat=ln):
                lst = list(range(k)); outb = []
                for j in seq:
                    c = lst.pop(j); lst.insert(0, c); outb.append(c)
                recs, i = [], 0
                while i < len(outb):
                    j = i
                    while j < len(outb) and outb[j] == outb[i]:
                        j += 1
                    r = j - i
                    while r > 0:
                        w = min(r, cap); recs.append((outb[i] << 8) | w); r -= w
                    i = j
                bad = any(((a ^ b) < 0x100) and ((a & 0xFF) != cap) for a, b in zip(recs, recs[1:]))
                assert not bad, (k, seq)
                checked += 1
    return checked

def main():
    res = {"blocks": {}, "x1": {}, "bound": {}}
    agg = {k: [0, 0, 0] for k in RANGES}; m_sum = 0; rec_sum = 0
    for b in BLOCKS:
        cost = F.parse(F.CG.format(b))
        d = load(("x1", b)); L = bytes(d.L); recs = records(L)
        assert records_injective(recs)
        row = {"records": len(recs)}
        for k, rs in RANGES.items():
            v = F.total(cost, F.ranges(rs)); row[k] = v[:3]
            for t in range(3): agg[k][t] += v[t]
        res["blocks"][b] = row; rec_sum += len(recs)
        m_sum += {1: 89_874, 51: 186_686, 379: 191_138}[b]   # captures/blocks.md
    # per-unit ratios (callgrind, deterministic) scaled to x1 counts
    ir_per_rec = agg["records_injective"][0] / rec_sum
    meta_ir = agg["seal_meta_lines"][0] + agg["rle_swar_inline"][0] + agg["rle_scan_long"][0]
    seal_ir = agg["seal_loop_lines"][0] + agg["rle_swar_inline"][0] + agg["rle_scan_long"][0]
    share = meta_ir / seal_ir
    x1 = res["x1"]
    x1["records_injective_Ir"] = ir_per_rec * X1["runs"]
    x1["seal_meta_Ir"] = meta_ir / m_sum * X1["m"]
    x1["interior_tests_Ir"] = (agg["rle_swar_inline"][0] + agg["rle_scan_long"][0]) / m_sum * X1["m"]
    x1["edited_length_Ir"] = agg["rle_edited_length"][0] / m_sum * X1["m"]
    x1["arena_ret_start_Ir"] = agg["arena_ret_start"][0] / m_sum * X1["m"]
    x1["wire_aa_lines_Ir"] = agg["wire_aa_lines"][0] / m_sum * X1["m"]
    x1["seal_meta_share_of_seal_Ir"] = share
    ms = lambda ir, ipc: ir / ipc / P["ghz"] / 1e6
    B = res["bound"]
    B["records_injective_ms"] = [ms(x1["records_injective_Ir"], 4), ms(x1["records_injective_Ir"], 3)]
    B["seal_meta_ms_SCREEN"] = [share * P["seal_band_ns"] * X1["bands"] / 1e6, share * P["seal_stage_ms"]]
    B["seal_meta_ms_bottom_up_ipc3"] = ms(x1["seal_meta_Ir"], 3)
    B["interior_tests_ms_ipc3"] = ms(x1["interior_tests_Ir"], 3)
    B["arena_ret_start_ms_ipc2_4"] = [ms(x1["arena_ret_start_Ir"], 4), ms(x1["arena_ret_start_Ir"], 2)]
    B["edited_length_ms"] = P["rle1_stage_ms"]
    B["aa_wiring_premium_cap_ms"] = P["wire_gap_cap_ms"]
    rle_all_free = P["rle1_stage_ms"] + B["seal_meta_ms_SCREEN"][1] + B["arena_ret_start_ms_ipc2_4"][1] + P["wire_gap_cap_ms"]
    B["rle1_all_in_if_free_ms_upper"] = rle_all_free
    # floor of any exact RLE1 resolution on the whole set: one batched quartet test per band (>= 4 uops),
    # one test per new LONG byte (>= 0.19 uops/B, AVX2 32 B per ~6 uops), the 4,096-bounded hit search.
    long_bytes_x1 = agg["rle_scan_long"][0] / 1.9 / m_sum * X1["m"]   # scan_long ~1.9 Ir/B (13-B u128 stride)
    floor = (X1["bands"] * 4 + long_bytes_x1 * 0.19) / 4 / P["ghz"] / 1e6 + 0.4
    B["rle1_exact_floor_ms"] = floor
    B["rle1_unowned_ceiling_ms"] = P["rle1_stage_ms"] + B["seal_meta_ms_SCREEN"][1] - floor
    B["crc_ceiling_ms"] = [P["crc_emit_ns_per_B"] * X1["out"] / 1e6 - P["crc_floor_cyc_per_B"] / P["ghz"] * X1["out"] / 1e6,
                           P["crc_stage_ms"] - P["crc_floor_cyc_per_B"] / P["ghz"] * X1["out"] / 1e6]
    B["mtf_exhaustive_cases"] = mtf_exhaustive()
    from load import blocks
    allb = list(blocks()); ok = 0
    for key in allb:
        if records_injective(records(bytes(load(key).L))):
            ok += 1
    B["captures_records_injective"] = f"{ok}/{len(allb)}"
    B["interior_tests_share_of_seal_Ir"] = (agg["rle_swar_inline"][0] + agg["rle_scan_long"][0]) / seal_ir
    B["interior_tests_ms_SCREEN"] = [B["interior_tests_share_of_seal_Ir"] * P["seal_band_ns"] * X1["bands"] / 1e6,
                                     B["interior_tests_share_of_seal_Ir"] * P["seal_stage_ms"]]
    res["agg"] = agg
    os.makedirs(os.path.join(HERE, "out"), exist_ok=True)
    with open(os.path.join(HERE, "out", "fmt_bound.json"), "w") as f:
        json.dump(res, f, indent=1, default=str)
    for k, v in agg.items():
        print(f"{k:22s} Ir {v[0]:>9,}  Bc {v[1]:>8,}  Bcm {v[2]:>6,}  (3 blocks)")
    print(f"records {rec_sum:,} (3 blocks), Ir/record {ir_per_rec:.3f}; m {m_sum:,}; seal meta share of seal Ir {share:.3f}")
    for k, v in x1.items():
        print(f"x1 {k:30s} {v:,.0f}" if isinstance(v, float) and v > 10 else f"x1 {k:30s} {v:.3f}")
    for k, v in B.items():
        print(f"bound {k:34s} {v}")

if __name__ == "__main__":
    main()
