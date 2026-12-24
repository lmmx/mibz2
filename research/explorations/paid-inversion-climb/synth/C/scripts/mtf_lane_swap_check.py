#!/usr/bin/env python3
"""Independent adversarial check of INV1 cell-mtf candidate 2, `mtf-lane-swap-move` (build-free).

The candidate keeps the front's 32-byte recency head in one YMM register X = [f0 | f1] and moves rank
r < 32 as  Y = vperm2i128(X, X, 1);  X' = vpshufb(X, [a|c]) | vpshufb(Y, [b|d]),  with the shipped
STEPS rows regrouped by lane and addressed through one register (no indexed load-op).

This script is written from scratch (it does not import the inventor's mtf_bound.py / mtf_census.py):

  A. PROVED (exhaustive): the STEPS rows transcribed from the shipped `steps()` (runs.rs:485-528 at
     10ffe9de12b6); a byte-exact AVX2 model (vpshufb lane semantics, bit-7 zeroing, vperm2i128 imm
     semantics, vpalignr, vpblendvb); the lane-swap body and the shipped 4-shuffle body equal the list
     move for every rank 0..31, as selection networks checked with position sentinels (no OR
     collisions); 20,000 random byte lists (0x00 and >= 0x80 included); the far path in YMM form
     (second() with below0 = X, epilogue vperm2i128 0x08 + vpalignr 15 + vmovd/vpor) equals the shipped
     far path for every t in 0..222 on random 256-byte lists.
  B. PROVED on the captures: every one of the 16 captured blocks decoded end to end by a YMM-model
     front (lane-swap near moves simulated instruction by instruction, YMM far path), compared with
     B.L and with a plain list reference (byte sequence, records cut at CAP 127, counts).
     Synthetic stress: random rank streams over 1..254 with in-use 255 (ranks 15, 16, 31, 32, 33, 254
     forced).
  C. PRICED: the i9 PMU decomposition (research/cost-map/results/i9-stage-counters.json) and the slot
     arithmetic of the candidate, re-derived; near-move share; the un-lamination split; the far path.
  D. SCREEN (llvm-mca, not a timing): the inventor's 10.23 vs 8.62 reproduced, and its cause isolated
     (llvm-mca issues a folded load-op only after the producer of its register operand has issued, so
     the load latency lands on the loop-carried list chain); split-load forms remove the artefact.

    python3 mtf_lane_swap_check.py [--json OUT] [--no-mca]

Inputs/pins: captures/ (MANIFEST.json, decoder 10ffe9de12b6); shipped source
/home/user/scratch/pic/base/src/runs.rs (pin 10ffe9de12b6); i9-stage-counters.json (v0.5.33, PR #3718);
hot-loop-chain-mtf-front/results/mca/hot-A.s; synth/C/scripts/mtf_hot_lane_swap.s; llvm-mca 18.
"""
import argparse
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
INV = HERE.parents[2]
ROOT = INV.parents[2]
sys.path.insert(0, str(INV / "captures"))
sys.path.insert(0, str(INV / "synth"))
from load import blocks, load  # noqa: E402
import tools as T  # noqa: E402

SRC = Path("/home/user/scratch/pic/base/src/runs.rs")
Z = 0x80
CAP = 127


# ---------------------------------------------------------------- A. AVX2 byte model ----------
def shipped_steps():
    """Line-for-line transcription of runs.rs `const fn steps()` (lines 485-528)."""
    t = [dict(a=[0] * 16, b=[Z] * 16, c=[0] * 16, d=[Z] * 16) for _ in range(32)]
    for nn in range(32):
        for i in range(16):
            if nn < 16:
                t[nn]["a"][i] = nn if i == 0 else ((i - 1) if i <= nn else i)
                t[nn]["c"][i] = i
            else:
                t[nn]["a"][i] = Z if i == 0 else i - 1
                t[nn]["c"][i] = Z if i == 0 else ((i - 1) if i <= nn - 16 else i)
                if i == 0:
                    t[nn]["b"][i] = nn - 16
                    t[nn]["d"][i] = 15
    return t


def check_source_matches_transcription():
    """Guard: the transcription's branches appear verbatim in the pinned source."""
    s = SRC.read_text()
    body = s[s.index("const fn steps() -> [Step; 32]"):s.index("static STEPS: [Step; 32] = steps();")]
    needles = ["t[nn].a[i] = if i == 0 {", "nn as u8", "(i - 1) as u8", "t[nn].c[i] = i as u8;",
               "t[nn].a[i] = if i == 0 { Z } else { (i - 1) as u8 };", "} else if i <= nn - 16 {",
               "t[nn].b[i] = (nn - 16) as u8;", "t[nn].d[i] = 15;", "const Z: u8 = 0x80;"]
    return all(n in body for n in needles)


def pshufb256(src, ctl):
    """vpshufb ymm: per 128-bit lane, out[i] = 0 if ctl[i] & 0x80 else src[lane + (ctl[i] & 15)].
    Works on object arrays of sentinels too (None = zero)."""
    out = [None] * 32
    for i in range(32):
        lane = 16 * (i // 16)
        c = ctl[i]
        out[i] = None if c & 0x80 else src[lane + (c & 15)]
    return out


def perm2i128(a, b, imm):
    def half(sel, zero):
        if zero:
            return [None] * 16
        return {0: a[:16], 1: a[16:], 2: b[:16], 3: b[16:]}[sel]
    return half(imm & 3, imm & 0x08) + half((imm >> 4) & 3, imm & 0x80)


def alignr256(a, b, imm):
    """vpalignr ymm (Intel operand order: _mm256_alignr_epi8(a, b, imm)): per lane (a:b) >> 8*imm."""
    out = []
    for lane in (0, 16):
        cat = list(b[lane:lane + 16]) + list(a[lane:lane + 16])
        out += cat[imm:imm + 16]
    return out


def por_sent(x, y):
    """vpor on sentinel vectors: exactly one side may be active at each position."""
    out = []
    for p, q in zip(x, y):
        if p is not None and q is not None:
            raise AssertionError("OR collision")
        out.append(p if q is None else q)
    return out


def lane_swap_rows(steps):
    """The regrouped table: row r = [a|c] (bytes 0..31) and [b|d] (bytes 32..63)."""
    return [(steps[r]["a"] + steps[r]["c"], steps[r]["b"] + steps[r]["d"]) for r in range(32)]


def lane_swap_move(X, rows, r):
    ac, bd = rows[r]
    Y = perm2i128(X, X, 0x01)            # [f1 | f0]
    return por_sent(pshufb256(X, ac), pshufb256(Y, bd))


def shipped_move(X, steps, r):
    """The shipped 4 x 128-bit vpshufb body on f0 = X[:16], f1 = X[16:] (xmm = one lane)."""
    f0, f1 = X[:16], X[16:]
    st = steps[r]
    sh = lambda s, k: pshufb256(list(s) + list(s), k + k)[:16]  # noqa: E731
    nf0 = por_sent(sh(f0, st["a"]), sh(f1, st["b"]))
    nf1 = por_sent(sh(f1, st["c"]), sh(f0, st["d"]))
    return nf0 + nf1


def list_move(lst, r):
    return [lst[r]] + lst[:r] + lst[r + 1:]


def prove_near(steps, rows, rng):
    tags = [("p", i) for i in range(32)]
    ok_ls = ok_sh = True
    for r in range(32):
        want = list_move(tags, r)
        ok_ls &= lane_swap_move(tags, rows, r) == want
        ok_sh &= shipped_move(tags, steps, r) == want
    # value check on random byte lists (sentinel None -> 0; values 0..255 incl. 0x00 and >= 0x80)
    ok_rand = True
    for _ in range(20000):
        r = int(rng.integers(0, 32))
        X = [int(v) for v in rng.integers(0, 256, 32)]
        got = [0 if v is None else v for v in lane_swap_move(X, rows, r)]
        ok_rand &= got == list_move(X, r)
    # table layout: rows 64 B, both 32-B halves inside one 64-B line when the table is 64-B aligned
    layout_ok = all((64 * r) // 64 == (64 * r + 63) // 64 for r in range(32))
    return dict(rank_0_31_lane_swap=ok_ls, rank_0_31_shipped=ok_sh, random_lists_20000=ok_rand,
                row_halves_in_one_line=layout_ok, table_bytes=32 * 64)


def second_model(tail, t, below0):
    """runs.rs second() (lines 541-578) on a 224-byte tail; below0 is a 32-byte vector whose high
    lane's last byte (list position 31) enters tail position 0. Returns (v, new_tail)."""
    v = tail[t]
    idx = list(range(32))
    rows = [list(tail[32 * j:32 * j + 32]) for j in range(7)]

    def on(r, below):
        return alignr256(r, perm2i128(r, below, 0x03), 15)

    new = list(tail)
    if t < 32:
        r0 = rows[0]
        sh = on(r0, below0)
        new[0:32] = [sh[i] if i <= t else r0[i] for i in idx]
    else:
        for j in range(7):
            below = below0 if j == 0 else rows[j - 1]
            sh = on(rows[j], below)
            new[32 * j:32 * j + 32] = [sh[i] if 32 * j + i <= t else rows[j][i] for i in idx]
    return v, new


def far_shipped(X, tail, t):
    f0, f1 = X[:16], X[16:]
    below0 = f1 + f1                                   # vinserti128(cast(f1), f1, 1)
    v, nt = second_model(tail, t, below0)
    nf1 = [f0[15]] + f1[:15]                           # _mm_alignr_epi8::<15>(f1, f0)
    nf0 = [v] + f0[:15]                                # (f0 << 8) | movd(v)
    return nf0 + nf1, nt, v


def far_ymm(X, tail, t):
    v, nt = second_model(tail, t, X)                   # below0 = X: X.hi = f1
    Tm = perm2i128(X, X, 0x08)                         # [0 | f0]
    Xn = alignr256(X, [0 if b is None else b for b in Tm], 15)
    Xn = [v] + Xn[1:] if Xn[0] == 0 else None          # vmovd(v) | X (byte 0 is zero)
    assert Xn is not None
    return Xn, nt, v


def prove_far(rng):
    ok = True
    for _ in range(3):
        L = [int(v) for v in rng.permutation(256)]
        X, tail = L[:32], L[32:]
        for t in range(223):
            a, ta, va = far_shipped(X, tail, t)
            b, tb, vb = far_ymm(X, tail, t)
            want = list_move(L, t + 32)
            ok &= (a == b == want[:32]) and (ta == tb == want[32:]) and va == vb == L[t + 32]
    return dict(far_t_0_222_ymm_equals_shipped_equals_list=ok)


# ---------------------------------------------------------------- B. end-to-end on captures ---
def runs_after(s, lit):
    """Run total of each literal (1 + bijective base-2 digits after it) and the opening run."""
    nxt = np.concatenate([lit[1:], [len(s)]])
    gaps = nxt - lit - 1
    tot = np.ones(len(lit), np.int64)
    for j in range(int(gaps.max()) + 1 if len(lit) else 0):
        has = gaps > j
        tot[has] += (s[lit[has] + 1 + j] + 1) << j
    q0 = int(lit[0]) if len(lit) else len(s)
    open_len = sum((int(s[j]) + 1) << j for j in range(q0))
    return tot, open_len


def decode_list(s, lit, init):
    lst = list(init)
    out = np.empty(len(lit), np.int64)
    for k, q in enumerate(lit):
        r = int(s[q]) - 1
        b = lst.pop(r)
        lst.insert(0, b)
        out[k] = b
    return out


def decode_ymm(s, lit, init, rows, full_sim_first):
    """YMM-model front: near moves simulated instruction by instruction for the first
    `full_sim_first` literals, then by the per-rank selection network the simulation defines
    (identical by A: each rank's body is a fixed selection network); far moves always simulated."""
    pad = list(init) + [0] * (256 - len(init))
    X, tail = pad[:32], pad[32:]
    tags = [("p", i) for i in range(32)]
    net = []
    for r in range(32):
        g = lane_swap_move(tags, rows, r)
        net.append(np.array([p[1] for p in g]))
    Xa = np.array(X, np.int64)
    out = np.empty(len(lit), np.int64)
    far = 0
    for k, q in enumerate(lit):
        sv = int(s[q])
        if sv < 33:
            if k < full_sim_first:
                Xa = np.array(lane_swap_move([int(v) for v in Xa], rows, sv - 1), np.int64)
            else:
                Xa = Xa[net[sv - 1]]
        else:
            far += 1
            Xl, tail, _ = far_ymm([int(v) for v in Xa], tail, sv - 33)
            Xa = np.array(Xl, np.int64)
        out[k] = int(Xa[0]) & 0xFF                     # vmovd r32, xmm(X); movzx
    return out, far


def records(c, tot, open_len, first):
    rec = []
    if open_len:
        rec.append((first, open_len))
    for b, t in zip(c.tolist(), tot.tolist()):
        rec.append((b, t))
    cut = []
    for b, t in rec:
        while t > 0:
            cut.append((b << 8) | min(t, CAP))
            t -= min(t, CAP)
    cnt = np.zeros(256, np.int64)
    for b, t in rec:
        cnt[b] += t
    return cut, cnt


def captures_check(rows, full_sim_first):
    res = {"x1": dict(blocks=0, literals=0, far=0, exact=0, rows=0, syms=0, records=0),
           "dev": dict(blocks=0, literals=0, far=0, exact=0, rows=0, syms=0, records=0)}
    per = []
    for b in blocks():
        B = load(b)
        s = np.asarray(B.syms).astype(np.int64)
        s = s[:-1]                                     # drop EOB (implicit in front_avx2_u8)
        L = np.asarray(B.L)
        init = sorted(set(np.unique(L).tolist()))
        lit = np.flatnonzero(s >= 2)
        tot, open_len = runs_after(s, lit)
        c_ref = decode_list(s, lit, init)
        c_ymm, far = decode_ymm(s, lit, init, rows, full_sim_first)
        Ld = np.concatenate([np.full(open_len, init[0], np.uint8), np.repeat(c_ymm.astype(np.uint8), tot)])
        rec_ref, cnt_ref = records(c_ref, tot, open_len, init[0])
        rec_ymm, cnt_ymm = records(c_ymm, tot, open_len, init[0])
        ok = (np.array_equal(c_ref, c_ymm) and len(Ld) == len(L) and np.array_equal(Ld, L)
              and rec_ref == rec_ymm and np.array_equal(cnt_ref, cnt_ymm))
        R = res[b[0]]
        R["blocks"] += 1
        R["literals"] += len(lit)
        R["far"] += far
        R["exact"] += int(ok)
        R["rows"] += int(B.n)
        R["syms"] += len(s) + 1
        R["records"] += len(rec_ymm)
        per.append((f"{b[0]}-b{b[1]}", len(lit), far, ok))
    for tag, R in res.items():
        R["far_per_literal"] = round(R["far"] / R["literals"], 5)
        R["near_per_literal"] = round(1 - R["far"] / R["literals"], 5)
        R["rows_per_literal"] = round(R["rows"] / R["literals"], 3)
        R["syms_per_literal"] = round(R["syms"] / R["literals"], 4)
    return res, per


def synthetic_check(rows, rng, blocks_n=40, lits=6000):
    ok = True
    forced = [15, 16, 31, 32, 33, 254]
    for _ in range(blocks_n):
        u = 255
        init = sorted(rng.choice(256, u, replace=False).tolist())
        ranks = rng.integers(1, u, lits)
        ranks[:len(forced)] = forced
        # rank mix: half near-heavy, plus far ranks across 32..254
        s = np.empty(2 * lits, np.int64)
        s[0::2] = ranks + 1
        s[1::2] = rng.integers(0, 2, lits)             # one run digit after each literal
        lit = np.flatnonzero(s >= 2)
        c_ref = decode_list(s, lit, init)
        c_ymm, _ = decode_ymm(s, lit, init, rows, full_sim_first=lits)
        ok &= np.array_equal(c_ref, c_ymm)
    return dict(synthetic_blocks=blocks_n, literals_each=lits, in_use=255, exact=bool(ok))


# ---------------------------------------------------------------- C. pricing -----------------
def pricing(cap):
    sc = json.loads((ROOT / "research/cost-map/results/i9-stage-counters.json").read_text())
    lit_x4 = 4 * 15_147_621
    stage = T.STAGE_MS["mtf"]
    out = {}
    for build in ("default", "jcc32"):
        s = sc["builds"][build]["10t_direct"]["roles"]["all"]["stages"]["mtf_rle2"]
        out[build] = dict(cycles=s["cycles_med"] / lit_x4, insns=s["insns_med"] / lit_x4,
                          slots=s["retiring_pct"] / 100 * 4 * s["cycles_med"] / lit_x4,
                          miss=s["br_misses_med"] / lit_x4, ret=s["retiring_pct"], bad=s["bad_spec_pct"],
                          be=s["be_bound_pct"], fe=s["fe_bound_pct"])
    d = out["default"]
    ms_cyc = stage / d["cycles"]
    ms_slot = 0.25 * ms_cyc
    near = cap["x1"]["near_per_literal"]
    near_dev = cap["dev"]["near_per_literal"]
    far = cap["x1"]["far_per_literal"]
    # slot ledger (fused domain, Skylake rules; u = with un-lamination of indexed 3-operand VEX load-ops)
    shipped_move_u = 1 + 1 + 4 * 2 + 2 + 1 + 1          # cmp/jae, shl, 4 vpshufb (2 each), 2 vpor, vmovd, movzx
    shipped_move_f = 1 + 1 + 4 * 1 + 2 + 1 + 1          # same if indexed load-ops stayed fused
    lane_move = 1 + 1 + 1 + 1 + 2 + 1 + 1 + 1           # cmp/jae, shl, add, vperm2i128, 2 vpshufb, vpor, vmovd, movzx
    lane_idx_u = 1 + 1 + 1 + 2 * 2 + 1 + 1 + 1          # d5e95794-like indexed rows, un-laminated
    v1f_move = 1 + 1 + 1 + 4 + 2 + 1 + 1                # V1f: XMM pair, one-register rows
    sav_u = shipped_move_u - lane_move                  # 5
    sav_f = shipped_move_f - lane_move                  # 1
    oracle_ms_slot = 13.3 / 41.8 * stage / shipped_move_u
    far_miss_ms = far * 15_147_621 * 3.65 / 1e6         # the oracle also removed the far-move branch
    oracle_ms_slot_net = (13.3 / 41.8 * stage - far_miss_ms) / shipped_move_u
    # far path in YMM form: below0 = X (no vinserti128), epilogue 4 uops vs 4 -> -1 uop a far move
    far_delta_slots = -1 * far
    res = dict(
        pmu_default=d, pmu_jcc32=out["jcc32"], ms_per_cycle_lit=ms_cyc, ms_per_slot=ms_slot,
        shipped_move_slots_unlaminated=shipped_move_u, shipped_move_slots_fused=shipped_move_f,
        lane_swap_move_slots=lane_move, lane_swap_indexed_slots_unlaminated=lane_idx_u, v1f_move_slots=v1f_move,
        ceiling_inventor_5slots=sav_u * ms_slot,
        ceiling_near_only=(sav_u * near - far_delta_slots) * ms_slot,
        ceiling_oracle_price=sav_u * near * oracle_ms_slot,
        ceiling_oracle_price_net_far_miss=sav_u * near * oracle_ms_slot_net,
        no_unlamination_saving=sav_f * near * ms_slot,
        oracle_ms_slot=oracle_ms_slot, oracle_ms_slot_net=oracle_ms_slot_net, far_miss_ms=far_miss_ms,
        far_path_delta_ms=far_delta_slots * ms_slot,
        held_out_share_of_stage=sav_u * near_dev * 0.25 / d["cycles"],
        x1_share_of_stage=sav_u * near * 0.25 / d["cycles"],
        recurrence_floor_ms=5 * ms_cyc, shipped_recurrence_floor_ms=2 * ms_cyc,
        bar=T.BAR_MS, budget=T.hole(["Syms"], ["Runs"])["budget_direct"], stage=stage,
        pmu_slots_minus_insns=d["slots"] - d["insns"],
        hot_insns=26, hot_slots_unlaminated=29, hot_slots_fused=24,
    )
    return res


# ---------------------------------------------------------------- D. llvm-mca screen ---------
HOT_A = ROOT / "research/explorations/hot-loop-chain-mtf-front/results/mca/hot-A.s"
HOT_V1F = ROOT / "research/explorations/hot-loop-chain-mtf-front/results/mca/hot-V1f.s"
LANE = HERE / "mtf_hot_lane_swap.s"


def split_loads(text):
    """Rewrite every folded `vpshufb dst,src,XMM/YMMWORD PTR [..]` into a load + register shuffle
    (models the load issuing on its address and the ALU uop on its operands, as the hardware does)."""
    out, k = [], 11
    for line in text.splitlines():
        m = re.match(r"\s*vpshufb\s+(\w+),\s*(\w+),\s*(XMMWORD|YMMWORD) PTR (\[.*\])\s*$", line)
        if m:
            d, s, w, a = m.groups()
            tmp = ("xmm" if w == "XMMWORD" else "ymm") + str(k)
            k += 1
            out.append(f"vmovdqu {tmp},{w} PTR {a}")
            out.append(f"vpshufb {d},{s},{tmp}")
        else:
            out.append(line)
    return "\n".join(out) + "\n"


def mca(path, cpu, dispatch=None):
    cmd = ["llvm-mca", f"-mcpu={cpu}", "-iterations=200", str(path)]
    if dispatch:
        cmd.insert(2, f"-dispatch={dispatch}")
    r = subprocess.run(cmd, capture_output=True, text=True)
    m = re.search(r"Total Cycles:\s+(\d+)", r.stdout)
    u = re.search(r"Total uOps:\s+(\d+)", r.stdout)
    return round(int(m.group(1)) / 200, 2), int(u.group(1)) // 200


def mca_screen():
    base = {"A (shipped hot-A.s)": HOT_A.read_text(), "V1f": HOT_V1F.read_text(),
            "LS (inventor mtf_hot_lane_swap.s)": LANE.read_text()}
    lane = LANE.read_text()
    base["LS 1-cycle stand-in (vpshufd 0x4e)"] = lane.replace("vperm2i128 ymm3,ymm2,ymm2,0x1", "vpshufd ymm3,ymm2,0x4e")
    base["LS indexed rows (d5e95794-like, no add)"] = lane.replace("add    r8,rcx\n", "").replace(
        "[r8-0x40]", "[r8+rcx*1-0x40]").replace("[r8-0x20]", "[r8+rcx*1-0x20]")
    variants = dict(base)
    for k, v in base.items():
        variants[k + " | split loads"] = split_loads(v)
    rows = []
    with tempfile.TemporaryDirectory() as td:
        for i, (k, v) in enumerate(variants.items()):
            p = Path(td) / f"v{i}.s"
            p.write_text(v)
            row = dict(variant=k)
            row["skl_d6"], row["uops"] = mca(p, "skylake")
            row["skl_d4"], _ = mca(p, "skylake", 4)
            row["adl_d6"], _ = mca(p, "alderlake")
            rows.append(row)
    return rows


def mca_chain_evidence(path, it=30):
    """llvm-mca timeline of two steady-state iterations: (start, done) of each instruction. Shows the
    folded load-op issuing only after the producer of its register operand has issued, then taking
    its full load latency, so the list chain runs at ~8 (hot-A) / ~10 (lane swap) cycles."""
    r = subprocess.run(["llvm-mca", "-mcpu=skylake", "-iterations=60", "-timeline",
                        "-timeline-max-iterations=60", "-timeline-max-cycles=2000", str(path)],
                       capture_output=True, text=True).stdout
    tl = r.split("Timeline view:")[1]
    rows = {}
    for line in tl.splitlines():
        m = re.match(r"\[(\d+),(\d+)\]\s", line)
        if not m or int(m.group(1)) not in (it, it + 1):
            continue
        rest = line[10:]
        e, E = rest.find("e"), rest.find("E")
        name = re.sub(r"\s+", " ", rest.rstrip().split("   ")[-1].strip())
        rows[(int(m.group(1)), int(m.group(2)))] = (e if e >= 0 else E, E, name)
    keep = [k for k, v in sorted(rows.items()) if re.match(r"(vp|vperm|vmovd)", v[2])]
    return [(k, rows[k]) for k in keep]


# ---------------------------------------------------------------- main ------------------------
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json")
    ap.add_argument("--no-mca", action="store_true")
    ap.add_argument("--full-sim-first", type=int, default=4000,
                    help="literals per block simulated instruction by instruction before using the network")
    a = ap.parse_args()
    rng = np.random.default_rng(20261224)
    out = {}

    print("== A. PROVED: exhaustive move bodies (AVX2 byte model)")
    out["source_transcription_guard"] = check_source_matches_transcription()
    steps = shipped_steps()
    rows = lane_swap_rows(steps)
    out["near"] = prove_near(steps, rows, rng)
    out["far"] = prove_far(rng)
    print(f"  steps() transcription found in pinned source: {out['source_transcription_guard']}")
    print(f"  near: {out['near']}")
    print(f"  far:  {out['far']}")

    print("\n== B. PROVED on the captures: YMM-model front end to end (L, records, counts)")
    cap, per = captures_check(rows, a.full_sim_first)
    for name, k, far, ok in per:
        print(f"  {name:9s} literals {k:7d} far {far:6d} ({far / k:.4f}) exact {ok}")
    for tag in ("x1", "dev"):
        print(f"  pooled {tag}: {cap[tag]}")
    out["captures"] = cap
    out["synthetic"] = synthetic_check(rows, rng)
    print(f"  synthetic: {out['synthetic']}")

    print("\n== C. PRICED: slot ledger and i9 PMU")
    pr = pricing(cap)
    out["pricing"] = pr
    d = pr["pmu_default"]
    print(f"  PMU default 10t_direct per literal: cycles {d['cycles']:.3f} insns {d['insns']:.2f} "
          f"retired slots {d['slots']:.2f} mispredicts {d['miss']:.4f}; TMA ret {d['ret']:.1f} bad {d['bad']:.1f} "
          f"BE {d['be']:.1f} FE {d['fe']:.1f}")
    print(f"  slots - instructions = {pr['pmu_slots_minus_insns']:.2f} a literal (hot path: 26 insns, 29 slots "
          f"un-laminated, 24 fused)")
    print(f"  ms x1 per cycle a literal {pr['ms_per_cycle_lit']:.3f}; per fused slot {pr['ms_per_slot']:.4f}; "
          f"oracle {pr['oracle_ms_slot']:.3f} ({pr['oracle_ms_slot_net']:.3f} net of far-move mispredicts "
          f"{pr['far_miss_ms']:.2f} ms)")
    print(f"  move slots: shipped {pr['shipped_move_slots_unlaminated']} (un-laminated) / "
          f"{pr['shipped_move_slots_fused']} (fused); lane swap {pr['lane_swap_move_slots']}; "
          f"lane swap indexed {pr['lane_swap_indexed_slots_unlaminated']}; V1f {pr['v1f_move_slots']}")
    print(f"  ceiling (inventor, 5 slots every literal): {pr['ceiling_inventor_5slots']:.2f} ms x1")
    print(f"  ceiling (near moves only, far path -1 uop): {pr['ceiling_near_only']:.2f} ms x1")
    print(f"  at the oracle price: {pr['ceiling_oracle_price']:.2f}; net of far mispredicts "
          f"{pr['ceiling_oracle_price_net_far_miss']:.2f}")
    print(f"  if the i9 does not un-laminate: {pr['no_unlamination_saving']:.2f} ms x1")
    print(f"  far-path delta: {pr['far_path_delta_ms']:.3f} ms x1; share of mtf stage x1 "
          f"{pr['x1_share_of_stage']:.3f}, held-out {pr['held_out_share_of_stage']:.3f}")
    print(f"  recurrence floor of the stage: lane swap 5 cycles = {pr['recurrence_floor_ms']:.1f} ms x1 "
          f"(shipped 2 cycles = {pr['shipped_recurrence_floor_ms']:.1f}); bar {pr['bar']}, cell budget "
          f"{pr['budget']}")

    if not a.no_mca:
        print("\n== D. SCREEN (llvm-mca 18; cycles/iteration of the straight-line hot path; NOT a timing)")
        rows_m = mca_screen()
        out["mca"] = rows_m
        print(f"  {'variant':58s} {'uops':>4s} {'SKL d6':>7s} {'SKL d4':>7s} {'ADL d6':>7s}")
        for r in rows_m:
            print(f"  {r['variant']:58s} {r['uops']:4d} {r['skl_d6']:7.2f} {r['skl_d4']:7.2f} {r['adl_d6']:7.2f}")
        print("  steady-state vector chain in the llvm-mca timeline (iterations 30, 31; start/done cycle):")
        out["mca_chain"] = {}
        for label, p in (("hot-A", HOT_A), ("lane swap", LANE)):
            ev = mca_chain_evidence(p)
            out["mca_chain"][label] = [[list(k), list(v)] for k, v in ev]
            print(f"   {label}:")
            for (i, j), (s0, s1, name) in ev:
                print(f"     [{i},{j:2d}] start {s0:4d} done {s1:4d}  {name}")

    if a.json:
        Path(a.json).write_text(json.dumps(out, indent=1, default=float))
    print("\n" + json.dumps({k: out[k] for k in ("near", "far", "synthetic")}, default=float))


if __name__ == "__main__":
    main()
