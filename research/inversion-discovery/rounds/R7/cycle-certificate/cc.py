"""R7 cycle-certificate: shared exact kernels (pure Python, no oracles).

Conventions (BRIEF s1): F = sorted(L); psi[j] = L-row of F-row j's occurrence (stable argsort of L);
x_0 = p, x_{t+1} = psi[x_t]; T[t] = F[x_t].  LF = psi^-1.  Everything here reads only L (as a byte
sequence or as maximal runs), p and n, plus the stored CRC in the pipeline simulator.

Kernels:
  psi_of(L)                      standard permutation
  cycles_of(perm)                cycle id per row, list of cycle lengths
  runs_of(L)                     maximal runs (start, width, byte)
  run_gcd(L)                     gcd of maximal run widths (R1 Q1 contract)
  reduce_gcd(L, p)               (L'', p'') with every run width divided by g
  iet_pieces(L)                  psi as an r-piece IET: top (domain, F order) and bottom (image, row order)
  rauzy_cycles(L)                right-end Rauzy induction on psi with same-pair division (Zorich-type)
                                 -> (cycle count, steps, batches, divisions)   [standalone certificate]
  parity_pass(runs)              fused Pass-1 parity kernel: inv(L) mod 2 from runs with a 256-bit
                                 prefix-parity vector                          [necessary-only filter]
  closure_delivery(L, p, S)      orbit-local tour of the first return to S from p with the closure compare
                                 -> (output bytes, c_p, |S-tour|)             [by-product certificate]
  walk(L, p)                     reference walk (n steps)
  settle(T)                      bzip2 RLE1 decode + CRC-32 (MSB-first, 0x04C11DB7) -> (bytes, crc) or error
"""
from __future__ import annotations

from math import gcd


def psi_of(L):
    n = len(L)
    return sorted(range(n), key=lambda j: (L[j], j))


def inverse(perm):
    inv = [0] * len(perm)
    for i, v in enumerate(perm):
        inv[v] = i
    return inv


def cycles_of(perm):
    n = len(perm)
    cid = [-1] * n
    lens = []
    for s in range(n):
        if cid[s] >= 0:
            continue
        k = len(lens)
        x = s
        c = 0
        while cid[x] < 0:
            cid[x] = k
            x = perm[x]
            c += 1
        lens.append(c)
    return cid, lens


def runs_of(L):
    out = []
    n = len(L)
    i = 0
    while i < n:
        j = i
        while j < n and L[j] == L[i]:
            j += 1
        out.append((i, j - i, L[i]))
        i = j
    return out


def run_gcd(L):
    g = 0
    for _, w, _ in runs_of(L):
        g = gcd(g, w)
        if g == 1:
            return 1
    return g


def reduce_gcd(L, p):
    g = run_gcd(L)
    if g <= 1:
        return list(L), p, 1
    out = []
    for _, w, c in runs_of(L):
        out.extend([c] * (w // g))
    return out, p // g, g


def iet_pieces(runs):
    """psi as an IET with one piece per maximal run k: domain [f_k, f_k + w_k) (F rows) -> image
    [s_k, s_k + w_k) (L rows).  Returns widths, top order (by f) and bottom order (by s)."""
    cnt = {}
    for _, w, c in runs:
        cnt[c] = cnt.get(c, 0) + w
    C = {}
    acc = 0
    for c in sorted(cnt):
        C[c] = acc
        acc += cnt[c]
    seen = {}
    f = []
    for s, w, c in runs:
        f.append(C[c] + seen.get(c, 0))
        seen[c] = seen.get(c, 0) + w
    widths = [w for _, w, _ in runs]
    top = sorted(range(len(runs)), key=lambda k: f[k])
    bot = list(range(len(runs)))
    return widths, top, bot, f


def rauzy_cycles(runs, trace=None):
    """Right-end Rauzy induction on the r-piece discrete IET psi, down to width 0.

    Cycle count = sum of widths popped by selfClose (a piece last in both orders is the identity on its
    rows, i.e. that many whole cycles of psi: Elimination.selfClose_orbit).  Same-pair repetition (the
    loser re-inserted at the end again) is done by one division (Zorich-type acceleration).

    Returns (cycles, rauzy_steps, batches, divisions, max_pieces) where rauzy_steps counts unaccelerated
    right-end steps (a division of quotient q counts q) and batches counts maximal same-winner runs
    (Cost.zorichBatches convention: each selfClose/equal is its own batch).
    """
    widths, top, bot, _ = iet_pieces(runs)
    r = len(widths)
    w = list(widths)
    # doubly linked lists for top and bottom orders (sentinel -1)
    tn = [-1] * r
    tp = [-1] * r
    bn = [-1] * r
    bp = [-1] * r
    for a, b in zip(top, top[1:]):
        tn[a] = b
        tp[b] = a
    for a, b in zip(bot, bot[1:]):
        bn[a] = b
        bp[b] = a
    ttail = top[-1] if top else -1
    btail = bot[-1] if bot else -1
    alive = r
    cycles = 0
    steps = 0
    batches = 0
    divisions = 0
    last_winner = None  # (kind, id)
    W = sum(w)
    while ttail >= 0:
        if trace is not None:
            trace(steps, batches, W, alive)
        x = ttail
        y = btail
        aw = w[x]
        bw = w[y]
        if x == y:
            W -= aw
            cycles += aw
            steps += 1
            batches += 1
            last_winner = None
            # pop from both
            ttail = tp[x]
            if ttail >= 0:
                tn[ttail] = -1
            btail = bp[x]
            if btail >= 0:
                bn[btail] = -1
            alive -= 1
            continue
        if aw < bw:
            # botWins: x moves right after y in top; w[y] -= aw (y stays last in bottom)
            if tp[x] == y:
                # x stays last in top: same pair repeats while w[y] > aw -> division
                q = (bw - 1) // aw
                w[y] -= q * aw
                W -= q * aw
                steps += q
                if q > 1:
                    divisions += 1
            else:
                ttail = tp[x]
                tn[ttail] = -1
                nx = tn[y]
                tn[y] = x
                tp[x] = y
                tn[x] = nx
                if nx >= 0:
                    tp[nx] = x
                else:
                    ttail = x
                w[y] -= aw
                W -= aw
                steps += 1
            win = ("b", y)
            if win != last_winner:
                batches += 1
            last_winner = win
        elif bw < aw:
            # topWins: y moves right after x in bottom; w[x] -= bw (x stays last in top)
            if bp[y] == x:
                q = (aw - 1) // bw
                w[x] -= q * bw
                W -= q * bw
                steps += q
                if q > 1:
                    divisions += 1
            else:
                btail = bp[y]
                bn[btail] = -1
                nx = bn[x]
                bn[x] = y
                bp[y] = x
                bn[y] = nx
                if nx >= 0:
                    bp[nx] = y
                else:
                    btail = y
                w[x] -= bw
                W -= bw
                steps += 1
            win = ("t", x)
            if win != last_winner:
                batches += 1
            last_winner = win
        else:
            W -= aw
            # equal, x != y: merged piece has dom(y) and img(x): keep id y in top (y's slot),
            # put y into x's bottom slot; pop x from top tail and y from bottom tail.
            steps += 1
            batches += 1
            last_winner = None
            ttail = tp[x]
            tn[ttail] = -1  # ttail >= 0 because y is in top too
            btail = bp[y]
            bn[btail] = -1
            # replace x by y in bottom
            pb, nb = bp[x], bn[x]
            bp[y], bn[y] = pb, nb
            if pb >= 0:
                bn[pb] = y
            if nb >= 0:
                bp[nb] = y
            else:
                btail = y
            alive -= 1
    return cycles, steps, batches, divisions


ALL = (1 << 256) - 1


def parity_pass(runs):
    """Fused Pass-1 parity kernel.  Q bit c = parity of #(rows seen so far with byte <= c).
    For run (s, w, c): G = #(rows before s with byte > c) = s - #(<= c); inv += w * G.
    Only odd-width runs contribute or update.  Returns inv(L) mod 2."""
    Q = 0
    acc = 0
    for s, w, c in runs:
        if w & 1:
            acc ^= (s & 1) ^ ((Q >> c) & 1)
            Q ^= ALL ^ ((1 << c) - 1)
    return acc


def inversions(L):
    n = len(L)
    return sum(1 for i in range(n) for j in range(i + 1, n) if L[i] > L[j])


def walk(L, p, psi=None):
    n = len(L)
    if psi is None:
        psi = psi_of(L)
    F = sorted(L)
    out = []
    x = p
    for _ in range(n):
        out.append(F[x])
        x = psi[x]
    return out


def first_return(psi, S):
    """first-return map on S with return times and return words (computed here by walking: this is the
    test harness; any orbit-local construction gives the same statements)."""
    inS = set(S)
    F = None
    nxt = {}
    ln = {}
    for s in S:
        x = psi[s]
        k = 1
        while x not in inS:
            x = psi[x]
            k += 1
        nxt[s] = x
        ln[s] = k
    return nxt, ln


def closure_delivery(L, p, S, psi=None):
    """Tour of the first return to S (p in S) from p.  Emit each excursion's word; stop at the first
    return to p.  c_p = accumulated length.  If c_p < n, the reference output is W^inf cut at n, so the
    delivery repeats W (repeat_cycle doubling).  Returns (output, c_p, tour_len)."""
    n = len(L)
    if psi is None:
        psi = psi_of(L)
    F = sorted(L)
    nxt, ln = first_return(psi, S)
    W = []
    x = p
    tour = 0
    while True:
        # excursion word from x: F[x] F[psi x] ... (ln[x] bytes)
        y = x
        for _ in range(ln[x]):
            W.append(F[y])
            y = psi[y]
        tour += 1
        x = nxt[x]
        if x == p or len(W) >= n:
            break
    c_p = len(W)
    if c_p >= n:
        return W[:n], c_p, tour
    out = (W * (n // c_p + 1))[:n]
    return out, c_p, tour


# ---- bzip2 settle: RLE1 decode + CRC-32 ---------------------------------------------------------
def _crc_table():
    t = []
    for i in range(256):
        c = i << 24
        for _ in range(8):
            c = ((c << 1) ^ 0x04C11DB7) if (c & 0x80000000) else (c << 1)
            c &= 0xFFFFFFFF
        t.append(c)
    return t


CRC_T = _crc_table()


def crc32_bz(data):
    c = 0xFFFFFFFF
    for b in data:
        c = ((c << 8) & 0xFFFFFFFF) ^ CRC_T[((c >> 24) ^ b) & 0xFF]
    return c ^ 0xFFFFFFFF


def settle(T):
    """bzip2 RLE1: after 4 equal bytes x the next byte k gives k more x.  Ending right after a quartet
    is RunUnfinished.  Returns ('ok', bytes, crc) or ('err', reason)."""
    out = []
    i = 0
    n = len(T)
    run = 0
    prev = None
    while i < n:
        b = T[i]
        i += 1
        out.append(b)
        if b == prev:
            run += 1
        else:
            prev = b
            run = 1
        if run == 4:
            if i >= n:
                return ("err", "RunUnfinished")
            k = T[i]
            i += 1
            out.extend([b] * k)
            run = 0
            prev = None
    return ("ok", out, crc32_bz(out))


def decode(T, stored_crc):
    s = settle(T)
    if s[0] == "err":
        return s
    if s[2] != stored_crc:
        return ("err", "BlockCrc")
    return ("ok", tuple(s[1]))
