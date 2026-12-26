"""Per-block working-set ledger (KiB) for Open, body A (wiring-free composed chase), body B (A + page tape
placed over the dead arena) and body C (QueueTape: shipped wiring, the front's rank queue and the page tape share one
Program-owned span, the tape laid over the dead queue), from exact per-block counts, plus the frozen MODEL.md s4
traffic credit for each body.

Inputs: out/qc_train.tsv (qc_census.py, captures), research/cost-map/results/block-costs.tsv (exact per-block
counts of the same blocks: Open bands, initial nodes, put_bytes, pages, Huffman symbols, short/long bands, RLE1 runs),
model/inputs/twm-LEDGER.md s1 (per-structure means used where no per-block count exists: spill 4.0 KiB, spelling
35.1 KiB, lens 1.7 KiB, output 878.9 KiB).  Usage: python3 -B ws_ledger.py out/qc_train.tsv
"""
import csv
import sys

COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
MAN = "/tmp/claude-0/s/999598212557/scratchpad/uc/data/x1/manifest.tsv"
K = 1024.0
L2MIB = 2048.0            # 2 MiB L3 share at ten workers (KiB)
OUT_KIB = 878.9           # fresh output block (ledger mean)
SPILL, SPELL, LENS = 4.0, 35.1, 1.7


def rows(path):
    return list(csv.DictReader(open(path), delimiter="\t"))


def main(qc_path):
    qc = rows(qc_path)
    man = {int(r["ord"]): int(r["idx"]) for r in rows(MAN)}
    bc = {int(r["block"]): r for r in rows(COSTS)}
    out = []
    for r in qc:
        i = int(r["id"]); c = bc[man[i]]
        m = int(r["m"]); ns = int(r["ns"]); n0 = int(c["init_nodes"]); B = int(c["bands"])
        assert int(c["m"]) == m, (i, m, c["m"])
        S = int(c["huff_syms"])
        syms = S / K
        litone = 2 * (S // 64 + 3) * 8 / K
        strips = 12 * ns / K
        q_alloc, q_touch = float(r["q_alloc_kib"]), float(r["q_touch_kib"])
        flat = (int(c["put_bytes"]) + 256) / K
        edges_alloc = max(17 * ns + 12, m) * 4 / K
        arena = (5 * ns + 4 * n0) * 4 / K
        bands = B * 8 / K
        inline16 = (256 + int(c["bands_short"])) * 16 / K
        tape_res = (m // 256 + 98) * 512 / K
        tape_w = int(c["num_pages"]) * 512 / K
        # body A additions: W (8 B per 32 rows) and DB at Open's band count + chunk/epoch/anchor splits
        w = float(r["w_kib"])
        pieces_open = B + int(r["chunk_split"]) + int(r["epoch_split"]) + int(r["anchor_new"]) + 2 * int(c["rle1_runs"])
        db = pieces_open * 8 / K
        common = syms + litone + strips + flat + SPILL + bands + inline16 + LENS + SPELL
        ws_open = common + q_alloc + edges_alloc + tape_res
        ws_open_t = common + q_touch + max(m * 4 / K, arena) + tape_w
        ws_a = common + q_alloc + arena + w + db + tape_res
        ws_a_t = common + q_touch + arena + w + db + tape_w
        ws_b = common + q_alloc + max(arena, tape_res) + w + db
        ws_b_t = common + q_touch + max(arena, tape_w) + w + db
        # body C (shipped wiring, tape laid forward over the dead queue span)
        ws_c = common + max(q_alloc, tape_res) + edges_alloc
        ws_c_t = common + max(q_touch, tape_w) + max(m * 4 / K, arena)
        out.append(dict(id=i, m=m, B=B, pieces_open=pieces_open, links=round(m * 4 / K, 1), arena=round(arena, 1),
                        tape_res=round(tape_res, 1), q_alloc=q_alloc, w=w, db=round(db, 1),
                        ws_open=round(ws_open, 1), ws_open_t=round(ws_open_t, 1), ws_a=round(ws_a, 1),
                        ws_a_t=round(ws_a_t, 1), ws_b=round(ws_b, 1), ws_b_t=round(ws_b_t, 1), ws_c=round(ws_c, 1),
                        ws_c_t=round(ws_c_t, 1)))
    cols = list(out[0].keys())
    print("\t".join(cols))
    for o in out:
        print("\t".join(str(o[c]) for c in cols))
    nb = len(out)
    print("# blocks", nb)
    for c in cols[1:]:
        v = [o[c] for o in out]
        print(f"# mean {c:12s} {sum(v)/nb:10.1f}  min {min(v):9.1f}  max {max(v):9.1f}")
    for c in ("ws_open", "ws_open_t", "ws_a", "ws_a_t", "ws_b", "ws_b_t", "ws_c", "ws_c_t"):
        fit = sum(1 for o in out if o[c] + OUT_KIB < L2MIB)
        exc = sum(max(0.0, o[c] + OUT_KIB - L2MIB) for o in out) / nb
        print(f"# {c:10s} blocks with WS + output < 2 MiB: {fit}/{nb}; mean excess over 2 MiB {exc:.1f} KiB")


def credit(ledger_rows):
    """Frozen MODEL.md s4 credit: a removed structure's cliff misses are credited in full on a block whose new
    WS + output < 2 MiB, else in proportion removed / excess (capped at 1). Cliff totals (x4 MB of 2M-16M DLmw,
    model/inputs/twm-LEDGER.md s2): links = wire_fwd_edges_aa 139.86 + wire_fwd_slow 67.06; separate page tape =
    memset (Program::record) 129.15 + chase stores 33.89. Apportioned over blocks by the structure's size.
    B/B: each credited write-miss line also stops one refetch read (ledger s3), so 2 x MB / 838.8."""
    CL_LINKS, CL_TAPE = 139.86 + 67.06, 129.15 + 33.89
    res = {}
    for body, ws, removed in (("A", "ws_a", ("links",)), ("B", "ws_b", ("links", "tape_res")),
                              ("C", "ws_c", ("tape_res",))):
        num = {"links": 0.0, "tape_res": 0.0}
        den = {"links": 0.0, "tape_res": 0.0}
        for o in ledger_rows:
            excess = o["ws_open"] + OUT_KIB - L2MIB
            rem = o["ws_open"] - o[ws]
            f = 1.0 if o[ws] + OUT_KIB < L2MIB else min(1.0, max(0.0, rem / excess)) if excess > 0 else 1.0
            for s in removed:
                num[s] += o[s] * f
                den[s] += o[s]
        mb = sum(num[s] / den[s] * (CL_LINKS if s == "links" else CL_TAPE) for s in removed)
        res[body] = (mb, 2 * mb / 838.8, {s: round(num[s] / den[s], 4) for s in removed})
    return res


if __name__ == "__main__":
    import io, contextlib
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        main(sys.argv[1])
    lines = [l for l in buf.getvalue().splitlines() if l and not l.startswith("#")]
    head = lines[0].split("\t")
    rws = [dict(zip(head, [float(x) for x in l.split("\t")])) for l in lines[1:]]
    print(buf.getvalue(), end="")
    A2_2M = 68.6   # ledger s4: A2's 2 MiB DLmw cut (MB x4), almost all of it the Program::record tape memset
    for body, (mb, bb, fr) in credit(rws).items():
        print(f"# credit body {body}: {mb:.1f} MB x4 write misses credited (fractions {fr}); traffic -{bb:.3f} B/B "
              f"(4.121 -> {4.121 - bb:.3f}); lines x1 {mb * 1e6 / 64 / 4:,.0f}; CPU at 3 cycles/line, 4.85 GHz "
              f"{mb * 1e6 / 64 / 4 * 3 / 4.85e6:.2f} ms x1")
        if "tape_res" in fr:
            inc = mb - fr["tape_res"] * A2_2M
            print(f"#   increment over A2 (tape cliff less A2's 68.6 MB, same fraction): {inc:.1f} MB x4, "
                  f"-{2 * inc / 838.8:.3f} B/B")
