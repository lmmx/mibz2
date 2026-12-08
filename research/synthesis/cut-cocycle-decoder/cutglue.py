#!/usr/bin/env python3
"""Cut and glue for RLE1 and the bzip2 block CRC: reference, standard library only.

A state is IDLE (None) or (c, k) with byte c and k in 1..4: k equal bytes c read, all
emitted (eager emission); at k == 4 the next byte is a count of further copies of c.
Pieces are arbitrary nonempty words of the pre-RLE1 text; a cut of the forward walk at a
kept row set is a cut of the text at the corresponding positions (check 6).
"""
from __future__ import annotations

IDLE = None
MASK = 0xFFFFFFFF
POLY = 0x04C11DB7


# ---------------------------------------------------------------- the rule

def unrle_scalar(rle):
    """Transcription of src/rle.rs unrle_scalar from i = 0: (output, error or None)."""
    out, i, n = [], 0, len(rle)
    while i < n:
        c = rle[i]
        if i + 3 < n and rle[i + 1] == c and rle[i + 2] == c and rle[i + 3] == c:
            if i + 4 >= n:
                return out, "RunUnfinished"
            out.extend([c] * (4 + rle[i + 4]))
            i += 5
        else:
            out.append(c)
            i += 1
    return out, None


def step(s, x):
    """One byte: (next state, number of bytes emitted)."""
    if s is IDLE:
        return (x, 1), 1
    c, k = s
    if k == 4:
        return IDLE, x
    if x == c:
        return (c, k + 1), 1
    return (x, 1), 1


def step_bytes(s, x, out):
    if s is not IDLE and s[1] == 4:
        out.extend([s[0]] * x)
        return IDLE
    out.append(x)
    return (x, s[1] + 1) if (s is not IDLE and s[0] == x) else (x, 1)


def run(s, word):
    total = 0
    for x in word:
        s, e = step(s, x)
        total += e
    return s, total


def run_bytes(s, word, out):
    for x in word:
        s = step_bytes(s, x, out)
    return s


def eager_decode(word):
    """Serial eager decode from IDLE with the decoder's streaming-error output."""
    out = []
    s = run_bytes(IDLE, word, out)
    if s is not IDLE and s[1] == 4:
        return out[:-4], "RunUnfinished"
    return out, None


# ---------------------------------------------------------------- five cases

def reps(b):
    """Representatives of the five entering cases for a word beginning with b."""
    return (IDLE, (b, 1), (b, 2), (b, 3), ((b + 1) % 256, 4))


def classify(s, f):
    """Which of the five cases state s is, for a word beginning with byte f."""
    if s is IDLE:
        return 0
    c, k = s
    if k == 4:
        return 4
    return k if c == f else 0


def five_direct(word):
    """The five-case summary, computed by running the five representatives."""
    return tuple(run(r, word) for r in reps(word[0]))


# ---------------------------------------------------------------- normal form
#
# ('run', b, m)                     word = b^m
# ('brk', b, m5, A, B, N, D)        word = b^m d v, d != b, m5 = m % 5
#   cases i != i* follow track A, case i* = (4 - m) % 5 follows track B;
#   L_i = N + eps_i + D * [i == i*], eps_i = (b - 1) * [m5 + i >= 5].

def phase_state(b, p):
    return IDLE if p == 0 else (b, p)


def nf_direct(word):
    """Normal form from the word, by the head-run / break / two-track derivation."""
    b, n = word[0], len(word)
    m = 1
    while m < n and word[m] == b:
        m += 1
    if m == n:
        return ("run", b, m)
    d = word[m]
    A, LA = run((d, 1), word[m + 1:])
    B, LB = run(IDLE, word[m + 1:])
    N = m + (b - 1) * (m // 5) + 1 + LA
    D = (d - 1) + LB - LA
    return ("brk", b, m % 5, A, B, N, D)


def nf_expand(nf):
    """The five (exit state, length) pairs a normal form stands for."""
    if nf[0] == "run":
        _, b, m = nf
        return tuple((phase_state(b, (i + m) % 5), m + (b - 1) * ((m + i) // 5))
                     for i in range(5))
    _, b, m5, A, B, N, D = nf
    istar = (4 - m5) % 5
    out = []
    for i in range(5):
        eps = (b - 1) * (1 if m5 + i >= 5 else 0)
        out.append((B, N + eps + D) if i == istar else (A, N + eps))
    return tuple(out)


def nf_first(nf):
    return nf[1]


def nf_eval(nf, s):
    """(exit state, length) of the word from entering state s."""
    return nf_expand(nf)[classify(s, nf_first(nf))]


def nf_compose(x, y):
    """Normal form of the concatenation, from the two normal forms alone."""
    if x[0] == "run":
        _, b, m = x
        if y[1] == b:
            if y[0] == "run":
                return ("run", b, m + y[2])
            _, _, m5y, A, B, N, D = y
            carry = 1 if (m % 5) + m5y >= 5 else 0
            return ("brk", b, (m + m5y) % 5, A, B, N + m + (b - 1) * (m // 5 + carry), D)
        ey = nf_expand(y)
        (t0, l0), (t4, l4) = ey[0], ey[4]
        return ("brk", b, m % 5, t0, t4, m + (b - 1) * (m // 5) + l0, l4 - l0)
    _, b, m5, A, B, N, D = x
    tA, lA = nf_eval(y, A)
    tB, lB = nf_eval(y, B)
    return ("brk", b, m5, tA, tB, N + lA, D + lB - lA)


# ---------------------------------------------------------------- CRC

def _bitwise(byte):
    crc = byte << 24
    for _ in range(8):
        crc = ((crc << 1) ^ (POLY if crc & 0x80000000 else 0)) & MASK
    return crc


TABLE = tuple(_bitwise(x) for x in range(256))


def crc_update(crc, data):
    for x in data:
        crc = ((crc << 8) & MASK) ^ TABLE[(crc >> 24) ^ x]
    return crc


def block_crc(data):
    return crc_update(MASK, data) ^ MASK


def _polymulmod(a, b):
    """a * b mod P in GF(2)[x], 32-bit registers (MSB-first convention)."""
    r = 0
    for i in range(31, -1, -1):
        r = ((r << 1) ^ (POLY if r & 0x80000000 else 0)) & MASK
        if (b >> i) & 1:
            r ^= a
    return r


_XPOW = {}


def xpow8(n):
    """x^(8n) mod P: the operator that runs the register over n zero bytes."""
    if n in _XPOW:
        return _XPOW[n]
    result, base, e = 1, 1 << 8, n  # 1 is x^0; 1 << 8 is x^8
    while e:
        if e & 1:
            result = _polymulmod(result, base)
        base = _polymulmod(base, base)
        e >>= 1
    _XPOW[n] = result
    return result


def crc_shift(crc, n):
    """Register after n zero bytes; crc_update(r, t) == crc_shift(r, len t) ^ crc_update(0, t)."""
    return _polymulmod(crc, xpow8(n))


# ---------------------------------------------------------------- cut and glue

def sync_point(word):
    """Smallest p at which all five entering cases share a state, or None."""
    states = list(reps(word[0]))
    for p, x in enumerate(word):
        states = [step(s, x)[0] for s in states]
        if all(s == states[0] for s in states):
            return p + 1
    return None


def piece_work(word):
    """Independent per-piece work: everything that does not depend on the entering state.

    Returns (nf, head, tail_state0, tail_bytes, tail_exit, tail_crc0, tail_len).
    The tail is emitted from the merged state, so its bytes, length, exit state, zero-seeded
    CRC and CRC shift operator are the same whatever state the piece is entered in.
    """
    nf = nf_direct(word)
    p = sync_point(word)
    if p is None:
        return nf, list(word), None, [], None, 0, 0
    s0 = run(reps(word[0])[0], word[:p])[0]
    tail = []
    exit_state = run_bytes(s0, word[p:], tail)
    return nf, list(word[:p]), s0, tail, exit_state, crc_update(0, tail), len(tail)


def glue(pieces_work):
    """Serial glue: entering states and offsets by normal-form scan, then head bytes.

    Returns (output, error, crc, offsets) with the decoder's streaming-error output.
    """
    state, offset, offsets = IDLE, 0, []
    for nf, *_ in pieces_work:  # offsets and states from the summaries alone
        offsets.append((state, offset))
        state, length = nf_eval(nf, state)
        offset += length
    final_state, total = state, offset
    out = [None] * total
    reg = MASK
    for (nf, head, s0, tail, texit, tcrc, tlen), (s_in, off) in zip(pieces_work, offsets):
        hb = []
        s = run_bytes(s_in, head, hb)
        out[off:off + len(hb)] = hb
        reg = crc_update(reg, hb)
        if s0 is not None:
            assert s == s0, "head did not reach the merged state"
            out[off + len(hb):off + len(hb) + tlen] = tail
            reg = crc_shift(reg, tlen) ^ tcrc
    assert None not in out
    if final_state is not IDLE and final_state[1] == 4:
        return out[:-4], "RunUnfinished", None, offsets
    return out, None, reg ^ MASK, offsets


def cut(text, positions):
    bounds = [0] + sorted(positions) + [len(text)]
    return [text[bounds[i]:bounds[i + 1]] for i in range(len(bounds) - 1)]


# ---------------------------------------------------------------- BWT kept sets

def forward_walk_pieces(text, kept):
    """Cut the forward walk of the BWT of `text` at the kept rows.

    Rows are the sorted rotations (ties by start position); row j has label text[pos[j]]
    and forward successor the row of rotation pos[j] + 1. The walk starts at the primary
    row (the rotation starting at 0) and a new piece begins at every kept row visited after
    the first step.
    """
    n = len(text)
    pos = sorted(range(n), key=lambda i: (text[i:] + text[:i], i))
    row_of = {p: j for j, p in enumerate(pos)}
    j = row_of[0]
    pieces, cur = [], []
    for step_ in range(n):
        if step_ > 0 and j in kept:
            pieces.append(cur)
            cur = []
        cur.append(text[pos[j]])
        j = row_of[(pos[j] + 1) % n]
    pieces.append(cur)
    cuts = sorted(pos[j] for j in kept if pos[j] != 0)
    return pieces, cuts


def rle1_encode(raw):
    """bzip2's RLE1 (runs of 4..255 become 4 bytes and a count)."""
    out, i, n = [], 0, len(raw)
    while i < n:
        c, k = raw[i], 1
        while i + k < n and raw[i + k] == c and k < 255:
            k += 1
        if k >= 4:
            out.extend([c, c, c, c, k - 4])
        else:
            out.extend([c] * k)
        i += k
    return out
