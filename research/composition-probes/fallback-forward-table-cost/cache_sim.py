#!/usr/bin/env python3
"""Set-associative cache & DTLB simulator for fallback BWT construction and walks.

Models an i9-10900K-like hierarchy (64-byte lines, LRU):
  - L1D: 32 KiB, 8-way (64 sets) — per core
  - L2:  256 KiB, 4-way (1024 sets) — per core
  - L3:  20 MiB, 16-way (20480 sets) — shared across active workers
  - DTLB: 64 entries (4 KiB pages), 4-way (16 sets) — per core

Usage:
  python3 cache_sim.py TRACE_TEXT TRACE_ENWIKI
"""

from collections import OrderedDict
import sys

WIDTH = 49_152
Q = 30
LINE_B = 64


class SetCache:
    """Exact LRU set-associative cache tracking hits, misses, and writebacks."""

    def __init__(self, size_bytes, ways, line_bytes=LINE_B):
        self.ways = ways
        self.line_shift = line_bytes.bit_length() - 1
        n_lines = size_bytes // line_bytes
        self.n_sets = n_lines // ways
        self.set_mask = self.n_sets - 1
        self.sets = [OrderedDict() for _ in range(self.n_sets)]
        self.reads = 0
        self.writes = 0
        self.read_misses = 0
        self.write_misses = 0
        self.writebacks = 0

    def access(self, addr, is_write=False):
        line = addr >> self.line_shift
        s = self.sets[line % self.n_sets]
        if is_write:
            self.writes += 1
        else:
            self.reads += 1
        if line in s:
            s.move_to_end(line)
            if is_write:
                s[line] = True  # dirty
            return True
        if is_write:
            self.write_misses += 1
        else:
            self.read_misses += 1
        evicted_dirty = False
        if len(s) >= self.ways:
            _, evicted_dirty = s.popitem(last=False)
            if evicted_dirty:
                self.writebacks += 1
        s[line] = is_write
        return False

    @property
    def total_misses(self):
        return self.read_misses + self.write_misses


def load_trace(path):
    with open(path) as f:
        n, orig, m = map(int, f.readline().split())
        recs = [int(f.readline()) for _ in range(m)]
    return n, orig, recs


def build_forward_geometry(n, recs):
    """Exact forward-psi-lines piece geometry."""
    tiles = []
    hist = []
    i = 0
    pos = 0
    while pos < n:
        end = min((len(tiles) + 1) * WIDTH, n)
        lo = pos
        h = [0] * 256
        while pos < end:
            p = recs[i]
            i += 1
            c, w = p >> 8, p & 255
            h[c] += w
            pos += w
        tiles.append([lo, pos, 0])  # lo, hi, first_halfword
        hist.append(h)
    counts = [sum(h[c] for h in hist) for c in range(256)]
    pieces = []
    j = 0
    line = 0
    s = 0
    for c in range(256):
        for target, h in enumerate(hist):
            left = h[c]
            while left > 0:
                m = min(left, tiles[s][1] - j)
                pieces.append((j, j + m, 32 * line, c, target, s))
                line += (m + Q - 1) // Q
                left -= m
                j += m
                if j == tiles[s][1]:
                    # reserve 1 relay line
                    line += 1
                    s += 1
                    if s < len(tiles):
                        tiles[s][2] = 32 * line
    return tiles, hist, counts, pieces, line


def sim_constructors(name, n, recs):
    """Compare L1D/L2/DTLB traffic of shipped fill, strip build, and direct-staged build."""
    tiles, hist, counts, pieces, total_lines = build_forward_geometry(n, recs)
    # Base addresses spaced far apart to avoid accidental aliasing
    BASE_TT = 0x1000_0000
    BASE_REC = 0x2000_0000
    BASE_ARENA = 0x3000_0000
    BASE_RAMP = 0x4000_0000
    BASE_STAGE = 0x5000_0000
    BASE_HIST = 0x6000_0000
    BASE_CURSOR = 0x7000_0000

    # 1. Shipped runs::fill_avx2_trusted
    l1 = SetCache(32 * 1024, 8)
    l2 = SetCache(256 * 1024, 4)
    tlb = SetCache(64 * 4096, 4, line_bytes=4096)

    def acc(c1, c2, ct, addr, wr=False):
        if not c1.access(addr, wr):
            c2.access(addr, wr)
        ct.access(addr, wr)

    next_c = [0] * 256
    cum = 0
    for c in range(256):
        next_c[c] = cum
        cum += counts[c]
    q = 0
    last_out_line = -1
    for idx, p in enumerate(recs):
        c, w = p >> 8, p & 255
        acc(l1, l2, tlb, BASE_REC + idx * 2, False)
        acc(l1, l2, tlb, BASE_CURSOR + c * 4, True)
        # Sequential 4-byte writes to tt[q..q+w]
        end = q + w
        ln0 = (BASE_TT + q * 4) >> 6
        ln1 = (BASE_TT + (end - 1) * 4) >> 6
        for ln in range(ln0, ln1 + 1):
            if ln != last_out_line:
                acc(l1, l2, tlb, ln << 6, True)
                last_out_line = ln
        q = end
    ship_res = (l1.total_misses, l2.total_misses, l2.writebacks, tlb.total_misses)

    # 2. Strip constructor (hist + ramp + scatter + expand)
    l1 = SetCache(32 * 1024, 8)
    l2 = SetCache(256 * 1024, 4)
    tlb = SetCache(64 * 4096, 4, line_bytes=4096)
    # Pass 1: hist
    pos = 0
    t_idx = 0
    for idx, p in enumerate(recs):
        c, w = p >> 8, p & 255
        acc(l1, l2, tlb, BASE_REC + idx * 2, False)
        acc(l1, l2, tlb, BASE_HIST + (t_idx * 256 + c) * 2, True)
        pos += w
        if t_idx < len(tiles) and pos >= tiles[t_idx][1]:
            t_idx += 1
    # Pass 2: ramp + scatter (8-halfword stores into 256 dense buckets)
    cursor = [0] * 256
    cum = 0
    for c in range(256):
        cursor[c] = cum + 8 * c
        cum += counts[c]
    ri = 0
    for t_idx, (lo, hi, _) in enumerate(tiles):
        width = hi - lo
        # ramp fill
        for addr in range(BASE_RAMP, BASE_RAMP + width * 2, 64):
            acc(l1, l2, tlb, addr, True)
        src = 0
        while src < width:
            p = recs[ri]
            c, w = p >> 8, p & 255
            acc(l1, l2, tlb, BASE_REC + ri * 2, False)
            acc(l1, l2, tlb, BASE_RAMP + src * 2, False)
            acc(l1, l2, tlb, BASE_CURSOR + c * 4, True)
            dst = cursor[c]
            # Each 8-halfword (16B) copy touches dst..dst+8
            off = 0
            while off < w:
                a0 = BASE_ARENA + (dst + off) * 2
                a1 = a0 + 14
                acc(l1, l2, tlb, a0, True)
                if (a1 >> 6) != (a0 >> 6):
                    acc(l1, l2, tlb, a1, True)
                off += 8
            cursor[c] += w
            src += w
            ri += 1
    # Pass 3: expand (reverse pieces, read dense, write 64B lines)
    for j0, j1, first, c, tgt, src_t in reversed(pieces):
        start = BASE_ARENA + (j0 + 8 * c) * 2
        origin = BASE_ARENA + (2048 + first) * 2
        w = j1 - j0
        nlines = (w + Q - 1) // Q
        for ln in range(nlines - 1, -1, -1):
            acc(l1, l2, tlb, start + ln * Q * 2, False)
            acc(l1, l2, tlb, origin + ln * 64, True)
    strip_res = (l1.total_misses, l2.total_misses, l2.writebacks, tlb.total_misses)

    # 3. Direct-staged constructor (hist + 30-entry L1D staging buffer, flush full 64B line straight to arena)
    l1 = SetCache(32 * 1024, 8)
    l2 = SetCache(256 * 1024, 4)
    tlb = SetCache(64 * 4096, 4, line_bytes=4096)
    # Pass 1: hist
    pos = 0
    t_idx = 0
    for idx, p in enumerate(recs):
        c, w = p >> 8, p & 255
        acc(l1, l2, tlb, BASE_REC + idx * 2, False)
        acc(l1, l2, tlb, BASE_HIST + (t_idx * 256 + c) * 2, True)
        pos += w
        if t_idx < len(tiles) and pos >= tiles[t_idx][1]:
            t_idx += 1
    # Pass 2: scatter into 30-entry staging buffers (256 * 64B = 16 KiB in L1D!)
    # Flush full 64B aligned line directly to final arena ONLY when a line fills (or piece ends)!
    stage_len = [0] * 256
    # Map (c, src_tile) -> list of output lines (simplified exact count)
    dst_line = [0] * 256
    flushes = 0
    for t_idx, (lo, hi, _) in enumerate(tiles):
        pass
    # Assign exact piece line pointers per (c, target)
    piece_lines = {}
    for j0, j1, first, c, tgt, src_t in pieces:
        piece_lines.setdefault((c, tgt), []).append((j1 - j0, first // 32))
    cur_line = [0] * 256
    for c in range(256):
        if (c, 0) in piece_lines:
            cur_line[c] = piece_lines[(c, 0)][0][1]
    ri = 0
    dirty_bytes = set()
    for t_idx, (lo, hi, _) in enumerate(tiles):
        width = hi - lo
        src = 0
        while src < width:
            p = recs[ri]
            c, w = p >> 8, p & 255
            acc(l1, l2, tlb, BASE_REC + ri * 2, False)
            acc(l1, l2, tlb, BASE_STAGE + c * 64 + stage_len[c] * 2, True)
            stage_len[c] += w
            dirty_bytes.add(c)
            while stage_len[c] >= Q:
                acc(l1, l2, tlb, BASE_ARENA + cur_line[c] * 64, True)
                cur_line[c] += 1
                stage_len[c] -= Q
                flushes += 1
            src += w
            ri += 1
        # End of source tile: flush remaining partial lines for bytes active in this tile
        for c in dirty_bytes:
            if stage_len[c] > 0:
                acc(l1, l2, tlb, BASE_ARENA + cur_line[c] * 64, True)
                cur_line[c] += 1
                stage_len[c] = 0
                flushes += 1
        dirty_bytes.clear()
    staged_res = (l1.total_misses, l2.total_misses, l2.writebacks, tlb.total_misses)

    print(f"\n=== Cache Sim Constructor: {name} (n={n}, recs={len(recs)}, lines={total_lines}) ===")
    print(f"  {'variant':16s} {'L1D_miss':>10s} {'L2_miss':>10s} {'L2_wb':>10s} {'DTLB_miss':>10s} {'L2_bytes/row':>12s}")
    for lbl, (m1, m2, wb2, mt) in [
        ("shipped_fill", ship_res),
        ("strip_build", strip_res),
        ("direct_staged", staged_res),
    ]:
        bpr = (m2 + wb2) * 64 / n
        print(f"  {lbl:16s} {m1:10,d} {m2:10,d} {wb2:10,d} {mt:10,d} {bpr:12.2f}")
    print(f"  direct_staged total 64B arena line flushes: {flushes:,d} (vs strip {len(recs):,d} 16B stores + expand)")


def sim_shared_l3_walk(name, n, recs, orig, steps_per_worker=120_000):
    """Simulate concurrent random walks sharing a 20 MiB 16-way L3 (i9-10900K)."""
    import random
    tiles, hist, counts, pieces, total_lines = build_forward_geometry(n, recs)
    # Table footprints per worker:
    tt_bytes = n * 4
    fwd_bytes = total_lines * 64
    tt_lines = (tt_bytes + 63) // 64
    fwd_lines = total_lines

    print(f"\n=== Shared L3 (20 MiB, 16-way) Walk Sim: {name} (TT={tt_bytes/1048576:.2f} MiB, Fwd={fwd_bytes/1048576:.2f} MiB) ===")
    print(f"  {'workers':>7s} {'TT_set_MiB':>10s} {'TT_L3_miss%':>11s} {'Fwd_set_MiB':>11s} {'Fwd_L3_miss%':>12s}")
    rng = random.Random(42)
    for w in [1, 4, 5, 6, 7, 8, 10]:
        # Each worker touches a uniform random cache line inside its private table
        # (exact first-order model of 32-lane random BWT walk across independent blocks)
        l3_tt = SetCache(20 * 1024 * 1024, 16)
        l3_fw = SetCache(20 * 1024 * 1024, 16)
        total_ops = steps_per_worker * 2
        # Stride worker bases by 4 MiB aligned (no artificial set-index lockstep)
        bases_tt = [i * (4 * 1024 * 1024 + 64 * 131) for i in range(w)]
        bases_fw = [i * (4 * 1024 * 1024 + 64 * 131) for i in range(w)]
        for s in range(total_ops):
            wi = s % w
            l3_tt.access(bases_tt[wi] + rng.randrange(tt_lines) * 64, False)
            l3_fw.access(bases_fw[wi] + rng.randrange(fwd_lines) * 64, False)
        tt_pct = 100.0 * l3_tt.total_misses / total_ops
        fw_pct = 100.0 * l3_fw.total_misses / total_ops
        # Exclude cold compulsory misses in steady state? Report total and label clearly.
        # Compute steady-state by doing a warmup pass first!
        l3_tt2 = SetCache(20 * 1024 * 1024, 16)
        l3_fw2 = SetCache(20 * 1024 * 1024, 16)
        # Warmup
        for _ in range(w * max(tt_lines, fwd_lines) * 4):
            wi = rng.randrange(w)
            l3_tt2.access(bases_tt[wi] + rng.randrange(tt_lines) * 64, False)
            l3_fw2.access(bases_fw[wi] + rng.randrange(fwd_lines) * 64, False)
        # Measure
        l3_tt2.read_misses = l3_fw2.read_misses = 0
        l3_tt2.reads = l3_fw2.reads = 0
        meas = 200_000
        for s in range(meas):
            wi = s % w
            l3_tt2.access(bases_tt[wi] + rng.randrange(tt_lines) * 64, False)
            l3_fw2.access(bases_fw[wi] + rng.randrange(fwd_lines) * 64, False)
        print(f"  {w:7d} {w*tt_bytes/1048576:10.2f} {100.0*l3_tt2.read_misses/meas:10.2f}% "
              f"{w*fwd_bytes/1048576:11.2f} {100.0*l3_fw2.read_misses/meas:11.2f}%")


def main():
    for path in sys.argv[1:]:
        name = path.split("trace_")[-1].replace(".txt", "")
        n, orig, recs = load_trace(path)
        sim_constructors(name, n, recs)
        sim_shared_l3_walk(name, n, recs, orig)


if __name__ == "__main__":
    main()
