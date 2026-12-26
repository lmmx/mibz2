"""Modelled per-block access streams of the shipped Open route (0.5.38 layout) and of overlay stacks, replayed by
the deterministic LRU tool in lru/ (fully associative by exact stack distance, plus 16-way set-associative at 2 and
16 MiB).  E1-modelled: the stream is a model of the shipped code's structure touches (map/open-route.md s2-s3), not a
trace of the binary; it is calibrated against the 0.5.38 Cachegrind ledger (model/inputs/twm-LEDGER.md s2) in
calib.py before any stack is read.

Each block is a sequence of stages; inside a stage the listed segments are merged by fractional position (a stage
touches its structures in proportion).  Line touches are first touches within a stage (later touches of the same line
in the same stage are L1/L2 hits and do not change LL state between blocks).

Schedules:
  1w  : Plan(b) then Finish(b) on one worker, one Buffer recycled (the ledger's one-worker Cachegrind run).
  10w : the worker's Plan takes a recycled Buffer last used by another worker ~43 blocks ago (its lines are cold), and
        its Finish reads a different block's Buffer (cold) while writing that block's output.  Worker-lived lines
        persist across the worker's own blocks; the 2 MiB share stands for its slice of the shared L3.

Layouts (flags, combinable):
  a2    separate Program tape, monotonic length, no per-block zero fill (ledger variant A2)
  flat  O1 FlatEdges: the FlatSlice word tape in the edges tail past the largest possible arena
  strip O2 StripsDirect: the front writes strips straight into edges[0..3ns]; no r.strips, no C1 copy
  lit   O3 LitOneInEdges: the lit/one bitmaps live in dead edges (offset 0, or past the strip cap with strip)
  syms  O4 SymsInEdges: the Huffman symbols live in dead edges past lit/one (fallback hazard: see the md)
  lut   O5 LutInRle: the Huffman tables in the dead head of s.rle (the queue overwrites them in the front)
  qt    QueueTape (W1 C): the queue lives in the Buffer's tape span; the tape is laid over it (Buffer-lived)
Usage: python3 -B model.py SCHED FLAGS [x1|distinct]   (FLAGS: comma list or 'open'); prints the tool's table.
"""
import csv
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = HERE + "/lru/target/release/ots-lru"
PARAMS = {"x1": HERE + "/out/params-x1-train.tsv", "distinct": HERE + "/out/params-distinct-dev.tsv"}
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"
MAN = "/tmp/claude-0/s/999598212557/scratchpad/uc/data/x1/manifest.tsv"

LUT_BYTES = 22 * 1024          # Huffman LUTs written per block (ledger fill_lut cliff: 82,726 lines x1 / 233 blocks)
SPILL_BYTES = 16 * 1024        # spill.next (2.8 KB) + cuts re-zero (~12 KiB/blk, ledger D_nocuts)
CBYTES_PER_SYM = 50.9 * 1024 / 106150   # compressed input per Huffman symbol (ledger: 50.9 KiB a block)
SPELL_PER_LONG_BAND = 35.1 * 1024 / 458.7  # spelling bytes per long band (ledger 35.1 KiB, cost-map 458.7 long bands)
STRIP_CAP_BYTES = 3 * 21844 * 4  # Narrow strip cap (ns <= 21,844) x 12 B: 262,128 B


def rd(path):
    return [{k: (int(v) if k != "sset" else v) for k, v in r.items()} for r in csv.DictReader(open(path), delimiter="\t")]


def small_before(sset):
    """For x1: whether the Open block of each TRAIN ord is preceded in file order by a small non-Open block (the
    0.5.38 Buffer.pre <-> s.ll swap that makes the next Open block zero-fill its page tape).  Reads only cost-map rows up
    to the last TRAIN block (TRAIN is the file's first 117 Open blocks).  For distinct (every 25th block) assume the
    same 82% share in a deterministic pattern."""
    if sset != "x1":
        return lambda o: (o * 37) % 100 < 82
    rows = list(csv.DictReader(open(COSTS), delimiter="\t"))
    res, k, prev = {}, 0, "s"
    for r in rows:
        if r["is_open"] == "1":
            if k >= 117:
                break
            res[k] = prev == "s"
            k += 1
        prev = "O" if r["is_open"] == "1" else "s"
    return lambda o: res[o]


def al(x, a=64):
    return (x + a - 1) // a * a


class Gen:
    def __init__(self, sched, flags):
        self.sched, self.f = sched, set(flags)
        self.out = []
        self.next_region = 1000
        self.tape_len = {}      # region -> current Vec length (0.5.38 pre / A2 tape)
        self.tape_side = 0      # 0.5.38 1w: which of the two alternating Vecs the Buffer holds
        self.dict_side = 0      # 1w: which of the two alternating dictionary Vec sets the Kernel holds

    def fresh(self):
        self.next_region += 1
        return self.next_region

    def S(self, name):
        self.out.append(f"S {name}")

    def G(self, group, kind, region, off, nbytes, pat="s"):
        if nbytes > 0:
            self.out.append(f"G {group} {kind} {region} {int(off)} {int(nbytes)} {pat}")

    def block(self, p, memset_flag):
        f = self.f
        S, m, ns, N0 = p["S"], p["m"], p["ns"], p["N0"]
        flat = p["put_bytes"] + 256
        lb = (S // 64 + 3) * 8
        D = 256 + p["bands_short"]
        sp = int(SPELL_PER_LONG_BAND * p["bands_long"])
        res = (m // 256 + 98) * 512
        P = p["P"]
        q_lines = p["q_touch_lines"]
        used = p["used_chunks"]
        SYMS, LUT, LIT, ONE, RLE, SPILL, STRIPS, EDGES, BANDS = 1, 2, 3, 4, 5, 6, 7, 8, 9
        # ---- placements ----
        e_lo = al(STRIP_CAP_BYTES) if "strip" in f else 0
        if "lit" in f:
            lit_r, lit_o, one_r, one_o = EDGES, e_lo, EDGES, e_lo + al(lb)
            e_next = e_lo + 2 * al(lb)
        else:
            lit_r, lit_o, one_r, one_o = LIT, 0, ONE, 0
            e_next = e_lo
        syms_r, syms_o = (EDGES, e_next) if "syms" in f else (SYMS, 0)
        lut_r = RLE if "lut" in f else LUT
        arena_most = (17 * ns + 12) * 4
        flat_r, flat_o = (EDGES, al(arena_most + (4096 if 5 * ns < 1024 else 0))) if "flat" in f else (RLE, used * 2048)
        if "qt" in f and "flat" not in f:
            flat_o = 0          # QueueTape: the queue left s.rle; the word tape starts at s.rle[0]
        # Buffer regions for this Plan
        if self.sched == "1w":
            TAPE = 100 + (self.tape_side if "a2" not in f and "qt" not in f else 0)
            # Program::capture swaps the Kernel's inline16/lens/spelling with the Buffer's Program dictionary, so
            # with one Buffer the seal alternates between two dictionary Vec sets, block by block
            self.dict_side ^= 1
            DICT_I, DICT_L, DICT_S = 110 + 3 * self.dict_side, 111 + 3 * self.dict_side, 112 + 3 * self.dict_side
        else:
            TAPE, DICT_I, DICT_L, DICT_S = self.fresh(), self.fresh(), self.fresh(), self.fresh()
        q_r, q_base = (TAPE, 0) if "qt" in f else (RLE, 0)
        per_chunk = q_lines / used
        chunks = [(q_base + c * 2048, int(round(per_chunk * (c + 1))) - int(round(per_chunk * c))) for c in range(used)]
        # ---- H ----
        self.S("H0")
        self.G("lut.fill_lut", "w", lut_r, 0, LUT_BYTES)
        self.S("H")
        self.G("input.read", "r", self.fresh(), 0, int(CBYTES_PER_SYM * S))
        self.G("syms.memcpy", "w", syms_r, syms_o, S)
        self.S("BM")
        self.G("syms.bitmaps", "r", syms_r, syms_o, S)
        self.G("litone.bitmaps", "w", lit_r, lit_o, lb)
        self.G("litone.bitmaps", "w", one_r, one_o, lb)
        self.S("F")
        self.G("syms.front", "r", syms_r, syms_o, S)
        self.G("litone.front", "r", lit_r, lit_o, lb)
        self.G("litone.front", "r", one_r, one_o, lb)
        for off, ln in chunks:
            self.G("queue.front", "w", q_r, off, ln * 64)
        if "strip" in f:
            self.G("edges.front_strips", "w", EDGES, 0, 12 * ns)
        else:
            self.G("strips.front", "w", STRIPS, 0, 12 * ns)
        self.G("spill.front", "w", SPILL, 0, SPILL_BYTES)
        if "strip" not in f:
            self.S("C1")
            self.G("strips.memcpy", "r", STRIPS, 0, 12 * ns)
            self.G("edges.memcpy", "w", EDGES, 0, 12 * ns)
        self.S("C2")
        self.G("edges.induced", "r", EDGES, 0, 12 * ns)
        self.G("edges.induced", "w", EDGES, 12 * ns, 8 * ns + 16 * N0)
        self.G("flat.induced", "w", flat_r, flat_o, 256)
        self.S("C3")
        self.G("edges.elim", "w", EDGES, 20 * ns, 16 * N0)
        self.G("flat.elim", "w", flat_r, flat_o + 256, flat - 256)
        self.S("C4")
        self.G("edges.bottom", "w", EDGES, 20 * ns, 16 * N0)
        self.S("C5")
        self.G("edges.memset", "w", EDGES, 0, 4096)
        self.G("edges.seal", "r", EDGES, 20 * ns, 16 * N0)
        self.G("flat.seal", "r", flat_r, flat_o, flat)
        self.G("bands.induced", "w", BANDS, 0, 8 * p["B"])
        self.G("dict.induced", "w", DICT_I, 0, 16 * D)
        self.G("dict.induced", "w", DICT_L, 0, D)
        self.G("dict.memcpy", "w", DICT_S, 0, sp)
        self.S("W")
        self.G("bands.wire", "r", BANDS, 0, 8 * p["B"])
        for off, ln in chunks:
            self.G("queue.wire", "r", q_r, off, ln * 64)
        self.G("spill.wire", "r", SPILL, 0, SPILL_BYTES)
        self.G("edges.wire", "w", EDGES, 0, 4 * m, "r")
        # ---- record + chase ----
        if "qt" in f:
            end = max(al(used * 2048, 512), res)
            cur = self.tape_len.get(TAPE, 0)
            if self.sched == "1w" and end > cur:
                self.tape_len[TAPE] = end
            pages = (TAPE, end - 512 * P, 512 * P)
        elif "a2" in f:
            cur = self.tape_len.get(TAPE, 0)
            if res > cur:
                self.tape_len[TAPE] = res        # reserve_exact + growth (zero fill only of the new part)
            ln = self.tape_len[TAPE] if self.sched == "1w" else res
            pages = (TAPE, ln - 512 * P, 512 * P)
        else:
            cur = self.tape_len.get(TAPE, 0) if self.sched == "1w" else 0
            if memset_flag or self.sched != "1w":
                cur = 0 if memset_flag else res
            if res > cur:
                self.S("Rz")
                self.G("tape.memset", "w", TAPE, cur, res - cur)
                cur = res
            if self.sched == "1w":
                self.tape_len[TAPE] = cur
            pages = (TAPE, cur - 512 * P, 512 * P)
        self.S("R")
        self.G("edges.chase", "r", EDGES, 0, 4 * m, "r")
        self.G("tape.chase", "w", pages[0], pages[1], pages[2])
        # ---- finish ----
        if self.sched == "1w":
            fp, fi, fl, fs = pages, DICT_I, DICT_L, DICT_S
        else:
            fr = self.fresh()
            fp, fi, fl, fs = (fr, pages[1], pages[2]), self.fresh(), self.fresh(), self.fresh()
        self.S("X")
        self.G("tape.emit", "r", fp[0], fp[1], fp[2])
        self.G("dict.emit", "r", fi, 0, 16 * D)
        self.G("dict.emit", "r", fl, 0, D)
        self.G("dict.emit", "r", fs, 0, sp)
        self.G("output.spell", "w", self.fresh(), 0, p["out_bytes"])

    def small(self):
        """A small non-Open block between Open blocks (x1 1w only): the column route swaps Buffer.pre with s.ll,
        so in 0.5.38 the next Open block's tape is the other Vec, holding only the small block's bytes."""
        if "a2" not in self.f and "qt" not in self.f and self.sched == "1w":
            self.tape_side ^= 1
            self.tape_len[100 + self.tape_side] = 0


def stream(sched, flags, sset="x1"):
    g = Gen(sched, flags)
    sb = small_before(sset)
    for p in rd(PARAMS[sset]):
        o = p["ord"]
        pre_small = sb(o)
        if pre_small:
            g.small()
        g.out.append(f"B {o}")
        g.block(p, pre_small)
    return "\n".join(g.out) + "\n"


def run(sched, flags, sset="x1"):
    txt = stream(sched, flags, sset)
    r = subprocess.run([TOOL], input=txt.encode(), capture_output=True, check=True)
    lines = r.stdout.decode().splitlines()
    head = lines[1].split("\t")
    rows = [dict(zip(head, l.split("\t"))) for l in lines[2:]]
    for x in rows:
        for k in head[3:]:
            x[k] = int(x[k])
    meta = lines[0]
    return meta, rows


if __name__ == "__main__":
    sched = sys.argv[1]
    flags = [] if sys.argv[2] == "open" else sys.argv[2].split(",")
    sset = sys.argv[3] if len(sys.argv) > 3 else "x1"
    meta, rows = run(sched, flags, sset)
    print(meta)
    cols = ["level", "name", "kind", "touches", "cold", "fa2048", "fa16384", "sa2048", "sa16384"]
    print("\t".join(cols))
    for x in rows:
        print("\t".join(str(x[c]) for c in cols))
