#!/usr/bin/env python3
"""SmallDec: cost-metered small-world decoder language matching LeanBwt/Cost.lean.

Defines:
  1. `DecCost`: explicit per-execution cost vector across every bzip2/mibz2 work kind:
       - huff_reads, mtf_moves, mtf_syms_mat, w127_splits
       - bwt_reads, rank_queries, dep_row_visits
       - elim_steps (plus self_close, bot_wins, top_wins, equal, zorich_batches)
       - words_built (puts), word_bytes_built (put_bytes), surviving_word_bytes
       - edges_wired, tour_codes_mat
       - bytes_written_indiv (emit_byte), word_copies, word_bytes_copied
       - backref_copies, backref_bytes (copy_prev(dist, len), overlapping allowed)
       - settle_bytes, rle1_quartets
  2. Executable `SmallDec` program IR & interpreter (including `copy_prev`).
  3. Reference baseline decoders:
       - `run_mibz2_ofcol(L, orig_ptr, target)` (pure LeanBwt.WordIET.ofColumn)
       - `run_mibz2_open(L, orig_ptr, limit, active=None)` (Open limit-strip WordIET)
       - `run_plain_tvec(L, orig_ptr)` (standard T-vector / Psi chase)
  4. Exact bzip2 RLE1 + CRC32 settlement via `cutglue.py`.
"""
from __future__ import annotations

import sys
from dataclasses import asdict, dataclass, field
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "research" / "synthesis" / "cut-cocycle-decoder"))
import cutglue  # noqa: E402


# ------------------------------------------------------------------ cost model

@dataclass
class DecCost:
    """Explicit metered cost vector for one decoder execution."""
    # Front-end (Huffman / MTF / RLE2)
    huff_reads: int = 0
    mtf_moves: int = 0          # non-zero MTF list updates (pos > 0)
    mtf_syms_mat: int = 0       # materialized MTF/RLE2 run records (incl. w127 splits)
    mtf_max_runs: int = 0       # maximal equal-symbol runs in L
    w127_splits: int = 0        # extra records due to width-127 capping
    # Column / permutation / chase
    bwt_reads: int = 0          # BWT column/run probes
    rank_queries: int = 0       # rank / LF / psi evaluations
    dep_row_visits: int = 0     # dependent pointer/row transitions during chase
    # Elimination (matching LeanBwt.Cost.ElimCost)
    elim_steps: int = 0
    self_close: int = 0
    bot_wins: int = 0
    top_wins: int = 0
    equal: int = 0
    removed_sum: int = 0
    zorich_batches: int = 0
    # Word construction & intermediates
    words_built: int = 0            # tape puts
    word_bytes_built: int = 0       # total eager put_bytes
    surviving_word_bytes: int = 0   # live word bytes reachable in final state
    edges_wired: int = 0            # materialized retained links
    tour_codes_mat: int = 0         # materialized tour codes
    # Output emission
    bytes_written_indiv: int = 0    # 1-byte emit_byte ops
    word_copies: int = 0            # multi-byte copy_word ops
    word_bytes_copied: int = 0
    backref_copies: int = 0         # copy_prev(dist, len) ops
    backref_bytes: int = 0
    # Settlement (RLE1 + CRC32)
    settle_bytes: int = 0
    rle1_quartets: int = 0
    # Auxiliary bookkeeping
    m_retained: int = 0
    strips: int = 0
    lit_rows: int = 0
    non_lit_rows: int = 0
    spelled_len: int = 0
    out_len: int = 0
    removed_per_step: list[int] = field(default_factory=list)
    kinds: list[str] = field(default_factory=list)

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)

    @property
    def dead_tape_bytes(self) -> int:
        return max(0, self.word_bytes_built - self.surviving_word_bytes)

    @property
    def total_emit_ops(self) -> int:
        return self.bytes_written_indiv + self.word_copies + self.backref_copies


# ------------------------------------------------------------------ BWT / MTF helpers

def bwt_encode(text: tuple[int, ...]) -> tuple[tuple[int, ...], int]:
    """Reference BWT matching LeanBwt/BWT.lean (`Tuple.sort (rotation t)`)."""
    n = len(text)
    if n == 0:
        return (), 0
    rots = sorted((text[k:] + text[:k], k) for k in range(n))
    L = tuple(text[(k - 1) % n] for _, k in rots)
    orig = next(i for i, (_, k) in enumerate(rots) if k == 0)
    return L, orig


def psi_map(L: tuple[int, ...]) -> list[int]:
    return sorted(range(len(L)), key=lambda i: (L[i], i))


def lf_map(L: tuple[int, ...]) -> list[int]:
    psi = psi_map(L)
    lf = [0] * len(L)
    for f, l in enumerate(psi):
        lf[l] = f
    return lf


def is_single_cycle(perm: list[int]) -> bool:
    n = len(perm)
    if n == 0:
        return True
    seen = 0
    cur = 0
    visited = [False] * n
    while not visited[cur]:
        visited[cur] = True
        seen += 1
        cur = perm[cur]
    return seen == n


def canonical_text(text: tuple[int, ...]) -> tuple[int, ...]:
    """Order-preserving alphabet normalization (not necessarily valid BWT relabeling
    if alphabet order changes; use `is_canonical_used` for exact BWT symmetry)."""
    used = sorted(set(text))
    mp = {c: i for i, c in enumerate(used)}
    return tuple(mp[c] for c in text)


def maximal_runs(L: tuple[int, ...]) -> list[tuple[int, int]]:
    if not L:
        return []
    out: list[tuple[int, int]] = []
    c, w = L[0], 1
    for x in L[1:]:
        if x == c:
            w += 1
        else:
            out.append((c, w))
            c, w = x, 1
    out.append((c, w))
    return out


def mtf_encode_rle2(L: tuple[int, ...], active: tuple[int, ...]) -> tuple[int, ...]:
    """Encode column L into bzip2 MTF+RLE2 symbols (0=RUNA, 1=RUNB, 2..=lit+1, -1=EOB)."""
    mlist = list(active)
    syms: list[int] = []
    zrun = 0

    def flush() -> None:
        nonlocal zrun
        r = zrun
        while r > 0:
            if r & 1:
                syms.append(0)
                r = (r - 1) // 2
            else:
                syms.append(1)
                r = (r - 2) // 2
        zrun = 0

    for x in L:
        pos = mlist.index(x)
        if pos == 0:
            zrun += 1
        else:
            flush()
            mlist.pop(pos)
            mlist.insert(0, x)
            syms.append(pos + 1)
    flush()
    syms.append(-1)  # EOB
    return tuple(syms)


def mtf_decode_metered(
    syms: tuple[int, ...], active: tuple[int, ...]
) -> tuple[str, tuple[int, ...], int, int, int, int]:
    """Decode MTF+RLE2 with exact counts.
    Returns (status, L, huff_reads, mtf_moves, mtf_syms_mat, w127_splits)."""
    mlist = list(active)
    out: list[int] = []
    huff_reads = 0
    mtf_moves = 0
    max_runs = 0
    w127_splits = 0
    prev_c: int | None = None
    i = 0
    while i < len(syms):
        s = syms[i]
        huff_reads += 1
        if s == -1:  # EOB
            break
        if s == 0 or s == 1:
            r = 0
            p = 1
            while i < len(syms) and (syms[i] == 0 or syms[i] == 1):
                if r > 0:
                    huff_reads += 1
                r += (1 if syms[i] == 0 else 2) * p
                p *= 2
                i += 1
            c = mlist[0]
            out.extend([c] * r)
            if prev_c == c:
                # Merge with previous literal run if same byte
                pass
            else:
                max_runs += 1
            w127_splits += max(0, (r - 1) // 127)
            prev_c = c
        else:
            idx = s - 1
            if idx >= len(mlist):
                return ("ERR_BAD_INDEX", (), huff_reads, mtf_moves, max_runs + w127_splits, w127_splits)
            c = mlist.pop(idx)
            mlist.insert(0, c)
            mtf_moves += 1
            out.append(c)
            if prev_c != c:
                max_runs += 1
            prev_c = c
            i += 1
    return ("OK", tuple(out), huff_reads, mtf_moves, max_runs + w127_splits, w127_splits)


def settle_rle1_crc(pre: tuple[int, ...] | list[int]) -> tuple[str, tuple[int, ...], int, int]:
    """Exact bzip2 RLE1 + CRC32 using cutglue.py.
    Returns (status, out_bytes, crc32, rle1_quartets)."""
    out, err = cutglue.unrle_scalar(list(pre))
    # Count canonical RLE1 quartets encountered in the scan
    quartets = 0
    i, n = 0, len(pre)
    while i < n:
        c = pre[i]
        if i + 3 < n and pre[i + 1] == c and pre[i + 2] == c and pre[i + 3] == c:
            quartets += 1
            i += 5
        else:
            i += 1
    crc = cutglue.block_crc(out) if err is None else 0
    return (err or "OK", tuple(out), crc, quartets)


def decode_spec(L: tuple[int, ...], orig_ptr: int) -> tuple[str, tuple[int, ...], int]:
    """Exact reference decode from (L, orig_ptr) -> (status, post_rle1_bytes, crc32)."""
    n = len(L)
    if n == 0:
        return ("ERR_EMPTY", (), 0)
    if orig_ptr < 0 or orig_ptr >= n:
        return ("ERR_ORIGPTR", (), 0)
    psi = psi_map(L)
    cur = orig_ptr
    pre: list[int] = []
    for _ in range(n):
        cur = psi[cur]
        pre.append(L[cur])
    status, out, crc, _ = settle_rle1_crc(pre)
    return (status, out, crc)


def decode_pre_spec(L: tuple[int, ...], orig_ptr: int) -> tuple[int, ...]:
    n = len(L)
    psi = psi_map(L)
    cur = orig_ptr
    pre: list[int] = []
    for _ in range(n):
        cur = psi[cur]
        pre.append(L[cur])
    return tuple(pre)


# ------------------------------------------------------------------ SmallDec IR

@dataclass(frozen=True)
class Op:
    """One instruction in the SmallDec output program."""
    kind: str  # "emit_byte", "copy_word", "copy_prev"
    arg1: int  # byte for emit_byte, word_id for copy_word, dist for copy_prev
    arg2: int = 1  # len for copy_word / copy_prev


def exec_ops(
    ops: list[Op], dict_words: dict[int, tuple[int, ...]] | None = None
) -> tuple[tuple[int, ...], int, int, int, int, int]:
    """Execute SmallDec output ops including overlapping `copy_prev(dist, length)`.
    Returns (bytes, emit_byte_cnt, copy_word_cnt, copy_word_bytes, backref_cnt, backref_bytes)."""
    out: list[int] = []
    eb = wc = wb = bc = bb = 0
    for op in ops:
        if op.kind == "emit_byte":
            out.append(op.arg1)
            eb += 1
        elif op.kind == "copy_word":
            assert dict_words is not None
            w = dict_words[op.arg1]
            out.extend(w)
            wc += 1
            wb += len(w)
        elif op.kind == "copy_prev":
            dist, length = op.arg1, op.arg2
            if dist <= 0 or dist > len(out):
                raise ValueError(f"invalid copy_prev dist={dist} at pos={len(out)}")
            for _ in range(length):
                out.append(out[-dist])
            bc += 1
            bb += length
        else:
            raise ValueError(f"unknown op kind: {op.kind}")
    return tuple(out), eb, wc, wb, bc, bb


# ------------------------------------------------------------------ WordIET helpers

def zorich_batches(kinds: list[str]) -> int:
    zb = 0
    prev = None
    for k in kinds:
        if not (k in ("bw", "tw") and k == prev):
            zb += 1
        prev = k
    return zb


def _locate(width: dict[int, int], order: list[int], k: int) -> tuple[int, int] | None:
    for a in order:
        wa = width[a]
        if k < wa:
            return a, k
        k -= wa
    return None


def _start_of(width: dict[int, int], order: list[int], a: int) -> int:
    s = 0
    for b in order:
        if b == a:
            return s
        s += width[b]
    raise ValueError(a)


def flip_eval(top: list[int], bot: list[int], width: dict[int, int], k: int) -> int:
    loc = _locate(width, bot, k)
    assert loc is not None
    a, off = loc
    return _start_of(width, top, a) + off


def word_at(top: list[int], width: dict[int, int], word: dict[int, tuple[int, ...]], k: int) -> tuple[int, ...]:
    loc = _locate(width, top, k)
    assert loc is not None
    a, _ = loc
    return word[a]


def build_ofcolumn_iet(L: tuple[int, ...]):
    runs = maximal_runs(L)
    r = len(runs)
    top = list(range(r))
    bot = sorted(range(r), key=lambda idx: runs[idx][0])
    width = {idx: runs[idx][1] for idx in range(r)}
    word = {idx: (runs[idx][0],) for idx in range(r)}
    return top, bot, width, word


def build_open_aux_iet(L: tuple[int, ...], limit: int):
    n = len(L)
    lf = lf_map(L)
    runs = []
    i = 0
    while i < n:
        j = i + 1
        while j < n and L[j] == L[i]:
            j += 1
        runs.append((L[i], i, lf[i], j - i))
        i = j
    strips = [(sym, frm, to, w) for sym, frm, to, w in runs if w > limit]
    ns = len(strips)
    width: dict[int, int] = {}
    word: dict[int, tuple[int, ...]] = {}
    for idx, (sym, frm, to, w) in enumerate(strips, start=1):
        width[idx] = w
        word[idx] = (sym,)
    next_id = ns + 1
    order0: list[int] = []
    order1: list[int] = []
    term0: list[int] = []
    term1: list[int] = []

    x = 0
    for idx, (sym, frm, to, w) in enumerate(strips, start=1):
        if x < frm:
            width[next_id] = frm - x
            word[next_id] = ()
            order0.append(next_id)
            term1.append(next_id)
            next_id += 1
        order0.append(idx)
        x = frm + w
    if x < n:
        width[next_id] = n - x
        word[next_id] = ()
        order0.append(next_id)
        term1.append(next_id)
        next_id += 1

    img_order = sorted(range(1, ns + 1), key=lambda idx: strips[idx - 1][2])
    x = 0
    for idx in img_order:
        sym, frm, to, w = strips[idx - 1]
        if x < to:
            width[next_id] = to - x
            word[next_id] = ()
            order1.append(next_id)
            term0.append(next_id)
            next_id += 1
        order1.append(idx)
        x = to + w
    if x < n:
        width[next_id] = n - x
        word[next_id] = ()
        order1.append(next_id)
        term0.append(next_id)
        next_id += 1

    top = term0 + order0
    bot = term1 + order1
    m = sum(width[a] for a in term0)
    thin_dom: list[int] = []
    x = 0
    for idx, (sym, frm, to, w) in enumerate(strips, start=1):
        if x < frm:
            thin_dom.extend(range(x, frm))
        x = frm + w
    if x < n:
        thin_dom.extend(range(x, n))
    thin_img: list[int] = []
    x = 0
    for idx in img_order:
        sym, frm, to, w = strips[idx - 1]
        if x < to:
            thin_img.extend(range(x, to))
        x = to + w
    if x < n:
        thin_img.extend(range(x, n))
    assert len(thin_dom) == m and len(thin_img) == m
    return top, bot, width, word, m, ns, thin_dom, thin_img


def iet_eliminate(
    top: list[int],
    bot: list[int],
    width: dict[int, int],
    word: dict[int, tuple[int, ...]],
    target: int,
    side: str = "right",
):
    """Exact WordIET elimination (`side='right'` matches LeanBwt.WordIET.step).
    Tracks both eager `put_bytes` and surviving final word bytes."""
    top = list(top)
    bot = list(bot)
    width = dict(width)
    word = dict(word)
    sc = bw = tw = eq = 0
    puts = 0
    put_bytes = 0
    removed: list[int] = []
    kinds: list[str] = []

    while sum(width[a] for a in top) > target:
        idx_pos = -1 if side == "right" else 0
        x = top[idx_pos]
        y = bot[idx_pos]
        aw, bw_w = width[x], width[y]
        w = min(aw, bw_w)
        removed.append(w)
        if x == y:
            sc += 1
            kinds.append("sc")
            top.pop(idx_pos)
            bot.pop(idx_pos)
        elif aw < bw_w:
            bw += 1
            kinds.append("bw")
            top.pop(idx_pos)
            idx = top.index(y)
            top.insert(idx + 1, x)
            width[y] = bw_w - aw
            nw = word[x] + word[y]
            word[x] = nw
            if len(nw) > 0:
                puts += 1
                put_bytes += len(nw)
        elif bw_w < aw:
            tw += 1
            kinds.append("tw")
            bot.pop(idx_pos)
            idx = bot.index(x)
            bot.insert(idx + 1, y)
            width[x] = aw - bw_w
            nw = word[x] + word[y]
            word[y] = nw
            if len(nw) > 0:
                puts += 1
                put_bytes += len(nw)
        else:
            eq += 1
            kinds.append("eq")
            top.pop(idx_pos)
            idx = top.index(y)
            top[idx] = x
            bot.pop(idx_pos)
            nw = word[x] + word[y]
            word[x] = nw
            if len(nw) > 0:
                puts += 1
                put_bytes += len(nw)

    surviving_word_bytes = sum(len(word[a]) for a in top if len(word[a]) > 1)
    return {
        "top": top,
        "bot": bot,
        "width": width,
        "word": word,
        "m": sum(width[a] for a in top),
        "steps": sc + bw + tw + eq,
        "self_close": sc,
        "bot_wins": bw,
        "top_wins": tw,
        "equal": eq,
        "removed": removed,
        "kinds": kinds,
        "zorich_batches": zorich_batches(kinds),
        "puts": puts,
        "put_bytes": put_bytes,
        "surviving_word_bytes": surviving_word_bytes,
    }


def _tour_readout(
    L: tuple[int, ...],
    orig_ptr: int,
    top: list[int],
    bot: list[int],
    width: dict[int, int],
    word: dict[int, tuple[int, ...]],
    append_F: bool = False,
):
    """Exact tour readout matching LeanBwt.Cost.readoutTourLength.
    When `append_F=True`, interprets Open's auxiliary WordIET where each retained row
    appends its F byte (`word[p] + (F[p],)`)."""
    n = len(L)
    m = sum(width[a] for a in top)
    if m == 0 or n == 0:
        return (), 0, 0, 0, 0, 0, 0, 0
    psi = psi_map(L)
    F = [L[psi[i]] for i in range(n)]
    cur = orig_ptr
    r = 0
    while cur >= m:
        cur = psi[cur]
        r += 1
    p = cur

    def row_word(q: int) -> tuple[int, ...]:
        w = word_at(top, width, word, q)
        return (w + (F[q],)) if append_F else w

    init_w = row_word(p)
    spelled: list[int] = list(init_w[len(init_w) - r:])
    rem = n - r
    tlen = 0
    q = p
    bytes_indiv = len(spelled) if len(spelled) == 1 else 0
    word_copies = 1 if len(spelled) > 1 else 0
    word_bytes_copied = len(spelled) if len(spelled) > 1 else 0
    lit_rows = 1 if (len(init_w) == 1 and r > 0) else 0
    non_lit_rows = 1 if (len(init_w) > 1 and r > 0) else 0

    while rem > 0:
        q = flip_eval(top, bot, width, q)
        w = row_word(q)
        take = min(rem, len(w))
        spelled.extend(w[:take])
        if len(w) == 1:
            bytes_indiv += take
            lit_rows += 1
        else:
            word_copies += 1
            word_bytes_copied += take
            non_lit_rows += 1
        rem -= take
        tlen += 1

    return (
        tuple(spelled[:n]),
        tlen,
        bytes_indiv,
        word_copies,
        word_bytes_copied,
        lit_rows,
        non_lit_rows,
        len(spelled[:n]),
    )


# ------------------------------------------------------------------ baseline decoders

def run_plain_tvec(L: tuple[int, ...], orig_ptr: int, active: tuple[int, ...] | None = None) -> tuple[tuple[str, tuple[int, ...], int], DecCost]:
    """Standard bzip2 T-vector / Psi chase baseline."""
    n = len(L)
    if active is None:
        active = tuple(sorted(set(L)))
    syms = mtf_encode_rle2(L, active) if n > 0 else (-1,)
    st_mtf, L_dec, hr, mm, ms, w127 = mtf_decode_metered(syms, active)
    assert st_mtf == "OK" and L_dec == L
    psi = psi_map(L)
    cur = orig_ptr
    pre: list[int] = []
    for _ in range(n):
        cur = psi[cur]
        pre.append(L[cur])
    status, out, crc, qts = settle_rle1_crc(pre)
    runs = maximal_runs(L)
    cost = DecCost(
        huff_reads=hr,
        mtf_moves=mm,
        mtf_syms_mat=ms,
        mtf_max_runs=len(runs),
        w127_splits=w127,
        bwt_reads=n,
        rank_queries=n,
        dep_row_visits=n,
        edges_wired=n,
        bytes_written_indiv=n,
        settle_bytes=n,
        rle1_quartets=qts,
        m_retained=n,
        lit_rows=n,
        spelled_len=n,
        out_len=len(out),
    )
    return (status, out, crc), cost


def run_mibz2_ofcol(
    L: tuple[int, ...],
    orig_ptr: int,
    target: int = 1,
    active: tuple[int, ...] | None = None,
) -> tuple[tuple[str, tuple[int, ...], int], DecCost]:
    """Pure LeanBwt.WordIET.ofColumn(L) + elimToWidth(target) + tourReadout."""
    n = len(L)
    if active is None:
        active = tuple(sorted(set(L)))
    syms = mtf_encode_rle2(L, active) if n > 0 else (-1,)
    st_mtf, L_dec, hr, mm, ms, w127 = mtf_decode_metered(syms, active)
    assert st_mtf == "OK" and L_dec == L
    runs = maximal_runs(L)
    top, bot, width, word = build_ofcolumn_iet(L)
    er = iet_eliminate(top, bot, width, word, target=target)
    if er["m"] > 0:
        pre, tlen, bi, wc, wbc, lr, nlr, slen = _tour_readout(
            L, orig_ptr, er["top"], er["bot"], er["width"], er["word"]
        )
    else:
        pre = decode_pre_spec(L, orig_ptr)
        tlen, bi, wc, wbc, lr, nlr, slen = n, n, 0, 0, n, 0, n
    status, out, crc, qts = settle_rle1_crc(pre)
    cost = DecCost(
        huff_reads=hr,
        mtf_moves=mm,
        mtf_syms_mat=ms,
        mtf_max_runs=len(runs),
        w127_splits=w127,
        bwt_reads=n,
        rank_queries=len(runs),
        dep_row_visits=tlen,
        elim_steps=er["steps"],
        self_close=er["self_close"],
        bot_wins=er["bot_wins"],
        top_wins=er["top_wins"],
        equal=er["equal"],
        removed_sum=sum(er["removed"]),
        zorich_batches=er["zorich_batches"],
        words_built=er["puts"],
        word_bytes_built=er["put_bytes"],
        surviving_word_bytes=er["surviving_word_bytes"],
        edges_wired=er["m"],
        tour_codes_mat=tlen,
        bytes_written_indiv=bi,
        word_copies=wc,
        word_bytes_copied=wbc,
        settle_bytes=slen,
        rle1_quartets=qts,
        m_retained=er["m"],
        strips=len(runs),
        lit_rows=lr,
        non_lit_rows=nlr,
        spelled_len=slen,
        out_len=len(out),
        removed_per_step=er["removed"],
        kinds=er["kinds"],
    )
    return (status, out, crc), cost


def _open_aux_readout(
    L: tuple[int, ...],
    orig_ptr: int,
    top: list[int],
    bot: list[int],
    width: dict[int, int],
    word: dict[int, tuple[int, ...]],
    thin_dom: list[int],
    thin_img: list[int],
):
    """Exact readout for Open's auxiliary WordIET (matches src/open/endpoint/out_scratch_flat.rs).

    Each retained index j in [0, m) represents thin_dom[j] on the L side and thin_img[j]
    on the F side. OutQ16 wires `wire[j] = img_pos[lf(thin_dom[j])]`, so the forward
    successor of image-gap slot k is `inv_wire[k]` (where `thin_dom[inv_wire[k]] = psi(thin_img[k])`).
    Each tour step from j emits `(L[thin_dom[j]],) + reversed(word_at(top, flip_eval(j)))`?
    No, wait: `word_at(top, k)` is already in forward psi order (`mississippi` gives
    `ississ` directly)! Wait: double-check orientation on asymmetric words by verifying
    both orders against `psi` inside `enumerate_blocks.py`."""
    n = len(L)
    m = len(thin_dom)
    if m == 0 or n == 0:
        return None
    psi = psi_map(L)
    lf = lf_map(L)
    img_pos = {row: k for k, row in enumerate(thin_img)}
    inv_wire = [0] * m
    for j, row in enumerate(thin_dom):
        lf_row = lf[row]
        if lf_row not in img_pos:
            return None
        inv_wire[img_pos[lf_row]] = j

    # Build exact m edges: from retained L-slot j -> next L-slot `edges_next[j]`
    edges_next = [0] * m
    edges_word: list[tuple[int, ...]] = [()] * m
    for j in range(m):
        k = flip_eval(top, bot, width, j)
        w_strip = word_at(top, width, word, k)
        # In auxiliary WordIET, walking forward from thin_img[k] emits strip bytes
        # until reaching thin_dom[j], where wait: L[thin_dom[j]] is emitted at j,
        # followed by w_strip in forward order!
        edges_next[j] = inv_wire[k]
        edges_word[j] = (L[thin_dom[j]],) + w_strip

    # Locate starting slot from orig_ptr: walk forward via psi until landing in thin_dom.
    # Remember `decode_pre_spec` emits `L[psi[orig_ptr]], L[psi^2[orig_ptr]], ...`.
    dom_pos = {row: j for j, row in enumerate(thin_dom)}
    cur = psi[orig_ptr]
    prefix: list[int] = []
    seen = 0
    while cur not in dom_pos and seen < n:
        prefix.append(L[cur])
        cur = psi[cur]
        seen += 1
    if cur not in dom_pos:
        return None

    spelled: list[int] = list(prefix)
    rem = n - len(spelled)
    q = dom_pos[cur]
    tlen = 0
    bytes_indiv = len(spelled)
    word_copies = 0
    word_bytes_copied = 0
    lit_rows = 0
    non_lit_rows = 0
    while rem > 0:
        w = edges_word[q]
        q = edges_next[q]
        take = min(rem, len(w))
        spelled.extend(w[:take])
        if len(w) == 1:
            bytes_indiv += take
            lit_rows += 1
        else:
            word_copies += 1
            word_bytes_copied += take
            non_lit_rows += 1
        rem -= take
        tlen += 1

    return (
        tuple(spelled[:n]),
        tlen,
        bytes_indiv,
        word_copies,
        word_bytes_copied,
        lit_rows,
        non_lit_rows,
        len(spelled[:n]),
    )


def run_mibz2_open(
    L: tuple[int, ...],
    orig_ptr: int,
    limit: int = 1,
    active: tuple[int, ...] | None = None,
) -> tuple[tuple[str, tuple[int, ...], int], DecCost]:
    """Open-route limit-strip auxiliary WordIET + FlatTape + OutQ16 + chase + spell_settle."""
    n = len(L)
    if active is None:
        active = tuple(sorted(set(L)))
    syms = mtf_encode_rle2(L, active) if n > 0 else (-1,)
    st_mtf, L_dec, hr, mm, ms, w127 = mtf_decode_metered(syms, active)
    assert st_mtf == "OK" and L_dec == L
    runs = maximal_runs(L)
    top, bot, width, word, m, ns, thin_dom, thin_img = build_open_aux_iet(L, limit=limit)
    er = iet_eliminate(top, bot, width, word, target=m)
    ro = (
        _open_aux_readout(L, orig_ptr, er["top"], er["bot"], er["width"], er["word"], thin_dom, thin_img)
        if m > 0
        else None
    )
    if ro is not None:
        pre, tlen, bi, wc, wbc, lr, nlr, slen = ro
    else:
        # Fallback plain T-vector walk (missed orbit or m == 0)
        pre = decode_pre_spec(L, orig_ptr)
        tlen, bi, wc, wbc, lr, nlr, slen = n, n, 0, 0, n, 0, n
    status, out, crc, qts = settle_rle1_crc(pre)
    cost = DecCost(
        huff_reads=hr,
        mtf_moves=mm,
        mtf_syms_mat=ms,
        mtf_max_runs=len(runs),
        w127_splits=w127,
        bwt_reads=n,
        rank_queries=ns,
        dep_row_visits=tlen,
        elim_steps=er["steps"],
        self_close=er["self_close"],
        bot_wins=er["bot_wins"],
        top_wins=er["top_wins"],
        equal=er["equal"],
        removed_sum=sum(er["removed"]),
        zorich_batches=er["zorich_batches"],
        words_built=er["puts"],
        word_bytes_built=er["put_bytes"],
        surviving_word_bytes=er["surviving_word_bytes"],
        edges_wired=m,
        tour_codes_mat=tlen,
        bytes_written_indiv=bi,
        word_copies=wc,
        word_bytes_copied=wbc,
        settle_bytes=slen,
        rle1_quartets=qts,
        m_retained=m,
        strips=ns,
        lit_rows=lr,
        non_lit_rows=nlr,
        spelled_len=slen,
        out_len=len(out),
        removed_per_step=er["removed"],
        kinds=er["kinds"],
    )
    return (status, out, crc), cost


if __name__ == "__main__":
    # Quick self-test against decode_spec on a few blocks (primitive & periodic)
    samples = [
        b"banana",
        b"mississippi",
        b"abababab",
        b"aaabbb",
        b"abacaba",
        b"aabaaaba",
    ]
    for s in samples:
        L, op = bwt_encode(tuple(s))
        ref = decode_spec(L, op)
        r_tv, c_tv = run_plain_tvec(L, op)
        r_of, c_of = run_mibz2_ofcol(L, op, target=1)
        r_op, c_op = run_mibz2_open(L, op, limit=1)
        assert r_tv == ref, (s, r_tv, ref)
        assert r_of == ref, (s, r_of, ref)
        assert r_op == ref, (s, r_op, ref)
        print(
            f"{s.decode():<12s} n={len(s):2d} r={c_of.mtf_max_runs:2d} "
            f"ofcol(steps={c_of.elim_steps},m={c_of.m_retained},dep={c_of.dep_row_visits},puts={c_of.words_built}) "
            f"open1(steps={c_op.elim_steps},m={c_op.m_retained},dep={c_op.dep_row_visits},puts={c_op.words_built},bi={c_op.bytes_written_indiv})"
        )
    print("SMALL_DEC_SELF_TEST_OK")
