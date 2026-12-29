"""Bounded grammar of candidate consecutive-tour summary representations.

Each grammar atom defines:
  - an exact semantic projection `eval(seg: TourSegment) -> Hashable`,
  - explicit per-summary payload bits/bytes (excluding backing tables),
  - explicit backing-table storage model (never hiding a decoded transcript),
  - constructor and composition operation classes.

Also implements three exact RLE1 action representations for comparison and discovery:
  1. `rle_fivecase`: 5-case table (52 B payload; frontier/atlas/products/2026-12-02-rle1-five-case-summary.md).
  2. `rle_twotrack`: 2-counter normal form (22 B payload; research/synthesis/cut-cocycle-decoder/cutglue.py).
  3. `rle_qf4`: 4-byte Quartet-Free exact RLE1 submonoid (extra 4 B beyond `byte_len`, zero extra
     unbounded counters!) with O(1) lossless promotion into `rle_twotrack` (`rle_hybrid_qf4_2t`).
"""

from __future__ import annotations

import hashlib
from dataclasses import dataclass
from typing import Any, Callable, Dict, Iterable, List, Optional, Sequence, Tuple

from oracle import IDLE, RLEState, TourSegment, unrle_run_len_only


# ---------------------------------------------------------------------------
# Quartet-free and RLE1 exact helper functions
# ---------------------------------------------------------------------------

def has_quartet_bytes(data: bytes) -> bool:
    """True iff `data` contains four identical consecutive bytes."""
    n = len(data)
    if n < 4:
        return False
    run = 1
    prev = data[0]
    for i in range(1, n):
        b = data[i]
        if b == prev:
            run += 1
            if run == 4:
                return True
        else:
            prev = b
            run = 1
    return False


def head_run_len(data: bytes) -> int:
    if not data:
        return 0
    b0 = data[0]
    i = 1
    n = len(data)
    while i < n and data[i] == b0:
        i += 1
    return i


def tail_run_len(data: bytes) -> int:
    if not data:
        return 0
    bn = data[-1]
    i = len(data) - 2
    run = 1
    while i >= 0 and data[i] == bn:
        run += 1
        i -= 1
    return run


# ---------------------------------------------------------------------------
# 1. Five-case RLE1 summary (52 B logical payload)
# ---------------------------------------------------------------------------

def rle_classify(s: RLEState, first_byte: int) -> int:
    if s is IDLE:
        return 0
    c, k = s
    if k == 4:
        return 4
    return k if c == first_byte else 0


def rle_reps(b: int) -> Tuple[RLEState, ...]:
    return (IDLE, (b, 1), (b, 2), (b, 3), ((b + 1) & 0xFF, 4))


def rle_fivecase_of_bytes(data: bytes) -> Tuple[Any, ...]:
    if not data:
        return ("empty",)
    b0 = data[0]
    cases = tuple(unrle_run_len_only(data, rep) for rep in rle_reps(b0))
    return ("fc", b0, cases)


def rle_fivecase_eval(fc: Tuple[Any, ...], s: RLEState) -> Tuple[RLEState, int]:
    if fc[0] == "empty":
        return (s, 0)
    _, b0, cases = fc
    return cases[rle_classify(s, b0)]


def rle_fivecase_compose(x: Tuple[Any, ...], y: Tuple[Any, ...]) -> Tuple[Any, ...]:
    if x[0] == "empty":
        return y
    if y[0] == "empty":
        return x
    _, b0, xcases = x
    out = []
    for st1, l1 in xcases:
        st2, l2 = rle_fivecase_eval(y, st1)
        out.append((st2, l1 + l2))
    return ("fc", b0, tuple(out))


# ---------------------------------------------------------------------------
# 2. Two-track normal form (22 B logical payload; mirrors cutglue.py)
# ---------------------------------------------------------------------------

def _phase_state(b: int, p: int) -> RLEState:
    return IDLE if p == 0 else (b, p)


def rle_twotrack_of_bytes(data: bytes) -> Tuple[Any, ...]:
    if not data:
        return ("empty",)
    b = data[0]
    n = len(data)
    m = 1
    while m < n and data[m] == b:
        m += 1
    if m == n:
        return ("run", b, m)
    d = data[m]
    A, LA = unrle_run_len_only(data[m + 1 :], (d, 1))
    B, LB = unrle_run_len_only(data[m + 1 :], IDLE)
    N = m + (b - 1) * (m // 5) + 1 + LA
    D = (d - 1) + LB - LA
    return ("brk", b, m % 5, A, B, N, D)


def rle_twotrack_expand(nf: Tuple[Any, ...]) -> Tuple[Tuple[RLEState, int], ...]:
    if nf[0] == "run":
        _, b, m = nf
        return tuple(
            (_phase_state(b, (i + m) % 5), m + (b - 1) * ((m + i) // 5))
            for i in range(5)
        )
    _, b, m5, A, B, N, D = nf
    istar = (4 - m5) % 5
    out = []
    for i in range(5):
        eps = (b - 1) if (m5 + i >= 5) else 0
        out.append((B, N + eps + D) if i == istar else (A, N + eps))
    return tuple(out)


def rle_twotrack_eval(nf: Tuple[Any, ...], s: RLEState) -> Tuple[RLEState, int]:
    if nf[0] == "empty":
        return (s, 0)
    return rle_twotrack_expand(nf)[rle_classify(s, nf[1])]


def rle_twotrack_compose(x: Tuple[Any, ...], y: Tuple[Any, ...]) -> Tuple[Any, ...]:
    if x[0] == "empty":
        return y
    if y[0] == "empty":
        return x
    if x[0] == "run":
        _, b, m = x
        if y[1] == b:
            if y[0] == "run":
                return ("run", b, m + y[2])
            _, _, m5y, A, B, N, D = y
            carry = 1 if (m % 5) + m5y >= 5 else 0
            return ("brk", b, (m + m5y) % 5, A, B, N + m + (b - 1) * (m // 5 + carry), D)
        ey = rle_twotrack_expand(y)
        (t0, l0), (t4, l4) = ey[0], ey[4]
        return ("brk", b, m % 5, t0, t4, m + (b - 1) * (m // 5) + l0, l4 - l0)
    _, b, m5, A, B, N, D = x
    tA, lA = rle_twotrack_eval(y, A)
    tB, lB = rle_twotrack_eval(y, B)
    return ("brk", b, m5, tA, tB, N + lA, D + lB - lA)


# ---------------------------------------------------------------------------
# 3. Synthesized 4-byte Quartet-Free RLE1 submonoid (QF4) + O(1) lossless promotion
# ---------------------------------------------------------------------------
# Representation for any non-empty quartet-free segment s of length L >= 1:
#   ("qf4", L, a, next_b, tail_b, h, t, is_mono)
# where:
#   L       = len(s) >= 1 (already carried by pre-RLE1 tour summary!)
#   a       = s[0]                                  (1 B)
#   next_b  = 0 if is_mono else s[h]                (1 B)
#   tail_b  = s[-1]                                 (1 B)
#   h       = head_run(s) in {1, 2, 3}              (2 bits)
#   t       = tail_run(s) in {1, 2, 3}              (2 bits)
#   is_mono = (L == h)                              (1 bit)
# Total extra storage beyond L: 4 bytes (32 bits, with 3 spare flag bits!).
# Note: when L == 0 (empty segment), ("empty",).


def qf4_of_bytes(data: bytes) -> Optional[Tuple[Any, ...]]:
    """Construct QF4 summary in one pass; returns None if `data` contains a quartet."""
    L = len(data)
    if L == 0:
        return ("empty",)
    if has_quartet_bytes(data):
        return None
    a = data[0]
    h = head_run_len(data)
    assert 1 <= h <= 3
    is_mono = (L == h)
    next_b = 0 if is_mono else data[h]
    tail_b = data[-1]
    t = tail_run_len(data)
    assert 1 <= t <= 3
    return ("qf4", L, a, next_b, tail_b, h, t, is_mono)


def qf4_eval(q: Tuple[Any, ...], s: RLEState) -> Tuple[RLEState, int]:
    """Exact RLE1 (exit_state, emitted_len) of a QF4 summary on ANY of the 1,025 states."""
    if q[0] == "empty":
        return (s, 0)
    _, L, a, next_b, tail_b, h, t, is_mono = q
    if s is IDLE:
        return ((tail_b, t), L)
    c, r = s
    if r == 4:
        # s[0] = a is consumed as count byte -> IDLE, then L - 1 literal quartet-free bytes
        rem = L - 1
        if rem == 0:
            return (IDLE, a)
        return ((tail_b, min(t, rem)), a + rem)
    if c != a:
        return ((tail_b, t), L)
    # c == a, 1 <= r <= 3
    if r + h < 4:
        if is_mono:
            return ((a, r + L), L)
        return ((tail_b, t), L)
    if r + h == 4:
        if is_mono:
            return ((a, 4), L)
        # s[0..h-1] completes (a, 4); s[h] = next_b is count byte -> IDLE; rem = L - h - 1 bytes
        rem = L - h - 1
        if rem == 0:
            return (IDLE, L - 1 + next_b)
        return ((tail_b, min(t, rem)), L - 1 + next_b)
    # r + h > 4: quartet completes at s[4-r-1], so s[4-r] == a is consumed as count byte!
    # Since r <= 3 and h <= 3, at most 1 copy of `a` remains in the head run -> still quartet-free!
    rem = L - (5 - r)
    if rem == 0:
        return (IDLE, L - 1 + a)
    return ((tail_b, min(t, rem)), L - 1 + a)


def qf4_promote_to_twotrack(q: Tuple[Any, ...]) -> Tuple[Any, ...]:
    """O(1) lossless promotion from 4-byte QF4 to 22-byte cut-cocycle Two-Track NF (zero scan!)."""
    if q[0] == "empty":
        return ("empty",)
    _, L, a, next_b, tail_b, h, t, is_mono = q
    if is_mono:
        return ("run", a, h)
    # Non-monochrome quartet-free: s = a^h ++ next_b ++ suffix (suffix len = L - h - 1, quartet-free)
    # Track A starts after a^h ++ next_b in state (next_b, 1), emitting L - h - 1 bytes -> (tail_b, t)
    # Track B starts after a^h ++ next_b (where next_b was count!) in IDLE, emitting L - h - 1 bytes
    rem = L - h - 1
    A: RLEState = (tail_b, t)
    B: RLEState = IDLE if rem == 0 else (tail_b, min(t, rem))
    # N = m + (b - 1)*(m // 5) + 1 + LA; here m = h < 5 so m // 5 == 0, LA = rem -> N = h + 1 + rem = L!
    # D = (d - 1) + LB - LA; here LB == LA == rem -> D = next_b - 1!
    return ("brk", a, h, A, B, L, next_b - 1)


def qf4_compose_closed(x: Tuple[Any, ...], y: Tuple[Any, ...]) -> Optional[Tuple[Any, ...]]:
    """Compose two QF4 summaries in O(1); returns None iff a seam quartet is formed."""
    if x[0] == "empty":
        return y
    if y[0] == "empty":
        return x
    _, L1, a1, next1, tail1, h1, t1, mono1 = x
    _, L2, a2, next2, tail2, h2, t2, mono2 = y
    if tail1 == a2 and t1 + h2 >= 4:
        return None  # Seam quartet created!
    L = L1 + L2
    is_mono = mono1 and mono2 and (a1 == a2)
    if mono1:
        if a1 == a2:
            h = h1 + h2
            next_b = 0 if is_mono else next2
        else:
            h = h1
            next_b = a2
    else:
        h = h1
        next_b = next1
    if mono2:
        if tail1 == tail2:
            t = t1 + t2
        else:
            t = t2
    else:
        t = t2
    return ("qf4", L, a1, next_b, tail2, h, t, is_mono)


def rle_hybrid_of_bytes(data: bytes) -> Tuple[Any, ...]:
    """Tagged union: 4-byte QF4 when quartet-free, 22-byte Two-Track NF otherwise."""
    q = qf4_of_bytes(data)
    if q is not None:
        return q
    return rle_twotrack_of_bytes(data)


def rle_hybrid_eval(h: Tuple[Any, ...], s: RLEState) -> Tuple[RLEState, int]:
    if h[0] == "empty":
        return (s, 0)
    if h[0] == "qf4":
        return qf4_eval(h, s)
    return rle_twotrack_eval(h, s)


def rle_hybrid_compose(x: Tuple[Any, ...], y: Tuple[Any, ...]) -> Tuple[Any, ...]:
    """O(1) composition staying in QF4 whenever seam is quartet-free, else promoting losslessly."""
    if x[0] == "empty":
        return y
    if y[0] == "empty":
        return x
    if x[0] == "qf4" and y[0] == "qf4":
        res = qf4_compose_closed(x, y)
        if res is not None:
            return res
        return rle_twotrack_compose(qf4_promote_to_twotrack(x), qf4_promote_to_twotrack(y))
    nx = qf4_promote_to_twotrack(x) if x[0] == "qf4" else x
    ny = qf4_promote_to_twotrack(y) if y[0] == "qf4" else y
    return rle_twotrack_compose(nx, ny)


# ---------------------------------------------------------------------------
# Grammar Atom Registry
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class SummaryAtom:
    """One bounded-grammar field or recipe primitive for consecutive tour segments."""

    name: str
    category: str  # "nav", "recipe", "quartet", "rle1"
    eval_fn: Callable[[TourSegment], Any]
    summary_bits: int          # bits stored per summary record (beyond shared byte_len if incremental)
    incremental_bytes: float   # bytes added to a summary record
    backing_cost_desc: str     # explicit backing data charged (never hidden!)
    construct_class: str       # "O(1)", "O(k)", "O(L)", "O(2L)", "O(5L)"
    compose_class: str         # "O(1)", "O(1)-dag", "O(L)", "none"
    description: str


def _hash64(b: bytes) -> str:
    return hashlib.blake2b(b, digest_size=8).hexdigest()


def _eval_quartet_free_3b(seg: TourSegment) -> Tuple[Any, ...]:
    """Minimal 3-byte composable QuartetFree summary (24 bits)."""
    d = seg.emitted_bytes
    if not d:
        return ("empty",)
    if has_quartet_bytes(d):
        return ("has_q",)
    h = head_run_len(d)
    t = tail_run_len(d)
    return ("qf3", d[0], h, d[-1], t, len(d) == h)


ATOMS: Dict[str, SummaryAtom] = {
    # --- Navigation / Tour-graph atoms ---
    "byte_len": SummaryAtom(
        name="byte_len",
        category="nav",
        eval_fn=lambda s: s.byte_len,
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="none",
        construct_class="O(k)",
        compose_class="O(1)",
        description="Total pre-RLE1 byte length of segment",
    ),
    "exit_row": SummaryAtom(
        name="exit_row",
        category="nav",
        eval_fn=lambda s: s.exit_row,
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="none",
        construct_class="O(k)",
        compose_class="O(1)",
        description="Retained row reached at end of segment: psi^steps(entry)",
    ),
    "entry_row": SummaryAtom(
        name="entry_row",
        category="nav",
        eval_fn=lambda s: s.entry,
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Starting retained row before first step",
    ),
    "step_count": SummaryAtom(
        name="step_count",
        category="nav",
        eval_fn=lambda s: s.steps,
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Number of retained-row first-return hops",
    ),
    "closes_cycle": SummaryAtom(
        name="closes_cycle",
        category="nav",
        eval_fn=lambda s: s.entry == s.exit_row,
        summary_bits=1,
        incremental_bytes=0.125,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="none",
        description="Whether entry_row == exit_row (closed orbit segment)",
    ),
    "entry_word_len": SummaryAtom(
        name="entry_word_len",
        category="nav",
        eval_fn=lambda s: len(s.entry_word),
        summary_bits=16,
        incremental_bytes=2.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Byte length of word(entry_row) for r0 bounds",
    ),
    "entry_word_bytes": SummaryAtom(
        name="entry_word_bytes",
        category="nav",
        eval_fn=lambda s: s.entry_word,
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="shared word dictionary (word[entry_row])",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Handle/bytes of word(entry_row) for start-inside-word r0 > 0",
    ),
    "first_word_len": SummaryAtom(
        name="first_word_len",
        category="nav",
        eval_fn=lambda s: len(s.first_word),
        summary_bits=16,
        incremental_bytes=2.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Byte length of first visited word word(psi(entry))",
    ),
    "last_word_len": SummaryAtom(
        name="last_word_len",
        category="nav",
        eval_fn=lambda s: len(s.last_word),
        summary_bits=16,
        incremental_bytes=2.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Byte length of last visited word word(exit_row)",
    ),
    # --- Spelling recipe atoms ---
    "recipe_hash": SummaryAtom(
        name="recipe_hash",
        category="recipe",
        eval_fn=lambda s: _hash64(s.emitted_bytes),
        summary_bits=64,
        incremental_bytes=8.0,
        backing_cost_desc="none (non-invertible digest)",
        construct_class="O(L)",
        compose_class="none",
        description="64-bit digest of emitted bytes (cannot spell or slice)",
    ),
    "recipe_row_span": SummaryAtom(
        name="recipe_row_span",
        category="recipe",
        eval_fn=lambda s: (s.graph.graph_id, s.entry, s.steps),
        summary_bits=64,
        incremental_bytes=8.0,
        backing_cost_desc="FULL backing (psi[0..m], words[0..m]) table (4m + dict)",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Lazy row-span recipe (entry, steps) referencing backing first-return graph",
    ),
    "recipe_token_seq": SummaryAtom(
        name="recipe_token_seq",
        category="recipe",
        eval_fn=lambda s: tuple(s.graph.words[v] for v in s.visited_rows),
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="2B/step TourTape + shared word dictionary (O(m) chase paid at build)",
        construct_class="O(k)",
        compose_class="O(k)",
        description="Materialized word-token sequence (Chase->Spelling TourTape)",
    ),
    "recipe_concat_dag": SummaryAtom(
        name="recipe_concat_dag",
        category="recipe",
        eval_fn=lambda s: s.emitted_bytes,  # extensional semantics; DAG structure priced separately
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="16B/DAG-node + shared base word dictionary (O(1) join, O(log q) power)",
        construct_class="O(1)",
        compose_class="O(1)-dag",
        description="Sliceable binary concatenation DAG / SLP handle with byte_len per node",
    ),
    "recipe_flat_bytes": SummaryAtom(
        name="recipe_flat_bytes",
        category="recipe",
        eval_fn=lambda s: s.emitted_bytes,
        summary_bits=64,
        incremental_bytes=8.0,
        backing_cost_desc="FULL flattened byte buffer O(L) copied per composition!",
        construct_class="O(L)",
        compose_class="O(L)",
        description="Flattened byte slice (fast consumption, expensive O(L) build/join)",
    ),
    # --- Quartet-freeness / boundary atoms ---
    "has_quartet": SummaryAtom(
        name="has_quartet",
        category="quartet",
        eval_fn=lambda s: has_quartet_bytes(s.emitted_bytes),
        summary_bits=1,
        incremental_bytes=0.125,
        backing_cost_desc="none",
        construct_class="O(L)",
        compose_class="none",
        description="Whether segment contains an interior 4-equal-byte run",
    ),
    "head_byte": SummaryAtom(
        name="head_byte",
        category="quartet",
        eval_fn=lambda s: s.emitted_bytes[0] if s.emitted_bytes else -1,
        summary_bits=8,
        incremental_bytes=1.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="First emitted byte of segment",
    ),
    "head_run_cap3": SummaryAtom(
        name="head_run_cap3",
        category="quartet",
        eval_fn=lambda s: min(3, head_run_len(s.emitted_bytes)),
        summary_bits=2,
        incremental_bytes=0.25,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Length of initial constant-byte run capped at 3",
    ),
    "head_run_cap4": SummaryAtom(
        name="head_run_cap4",
        category="quartet",
        eval_fn=lambda s: min(4, head_run_len(s.emitted_bytes)),
        summary_bits=3,
        incremental_bytes=0.375,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Length of initial constant-byte run capped at 4",
    ),
    "tail_byte": SummaryAtom(
        name="tail_byte",
        category="quartet",
        eval_fn=lambda s: s.emitted_bytes[-1] if s.emitted_bytes else -1,
        summary_bits=8,
        incremental_bytes=1.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Last emitted byte of segment",
    ),
    "tail_run_cap3": SummaryAtom(
        name="tail_run_cap3",
        category="quartet",
        eval_fn=lambda s: min(3, tail_run_len(s.emitted_bytes)),
        summary_bits=2,
        incremental_bytes=0.25,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Length of trailing constant-byte run capped at 3",
    ),
    "tail_run_cap4": SummaryAtom(
        name="tail_run_cap4",
        category="quartet",
        eval_fn=lambda s: min(4, tail_run_len(s.emitted_bytes)),
        summary_bits=3,
        incremental_bytes=0.375,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="Length of trailing constant-byte run capped at 4",
    ),
    "is_mono_short": SummaryAtom(
        name="is_mono_short",
        category="quartet",
        eval_fn=lambda s: (len(s.emitted_bytes) > 0 and len(s.emitted_bytes) <= 3 and head_run_len(s.emitted_bytes) == len(s.emitted_bytes)),
        summary_bits=1,
        incremental_bytes=0.125,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="1-bit flag: segment is monochrome of length <= 3",
    ),
    "all_same": SummaryAtom(
        name="all_same",
        category="quartet",
        eval_fn=lambda s: (len(s.emitted_bytes) > 0 and head_run_len(s.emitted_bytes) == len(s.emitted_bytes)),
        summary_bits=1,
        incremental_bytes=0.125,
        backing_cost_desc="none",
        construct_class="O(L)",
        compose_class="O(1)",
        description="1-bit flag: all bytes in segment are identical",
    ),
    "next_after_head_byte": SummaryAtom(
        name="next_after_head_byte",
        category="rle1",
        eval_fn=lambda s: (
            s.emitted_bytes[head_run_len(s.emitted_bytes)]
            if head_run_len(s.emitted_bytes) < len(s.emitted_bytes)
            else -1
        ),
        summary_bits=8,
        incremental_bytes=1.0,
        backing_cost_desc="none",
        construct_class="O(1)",
        compose_class="O(1)",
        description="First byte strictly after initial constant run (the unique non-head seam count byte for QF4)",
    ),
    # --- RLE1 action atoms ---
    "idle_rle_exit": SummaryAtom(
        name="idle_rle_exit",
        category="rle1",
        eval_fn=lambda s: unrle_run_len_only(s.emitted_bytes, IDLE)[0],
        summary_bits=16,
        incremental_bytes=2.0,
        backing_cost_desc="none",
        construct_class="O(L)",
        compose_class="none",
        description="RLE1 exit state when entered from IDLE",
    ),
    "idle_rle_len": SummaryAtom(
        name="idle_rle_len",
        category="rle1",
        eval_fn=lambda s: unrle_run_len_only(s.emitted_bytes, IDLE)[1],
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="none",
        construct_class="O(L)",
        compose_class="none",
        description="RLE1 emitted byte count when entered from IDLE",
    ),
    "rle_qf3": SummaryAtom(
        name="rle_qf3",
        category="quartet",
        eval_fn=_eval_quartet_free_3b,
        summary_bits=24,
        incremental_bytes=3.0,
        backing_cost_desc="none",
        construct_class="O(L)",
        compose_class="O(1)",
        description="Packed 3-byte composable QuartetFree certificate",
    ),
    "rle_qf4": SummaryAtom(
        name="rle_qf4",
        category="rle1",
        eval_fn=lambda s: qf4_of_bytes(s.emitted_bytes),
        summary_bits=32,
        incremental_bytes=4.0,
        backing_cost_desc="none (valid only on quartet-free segments; returns None otherwise)",
        construct_class="O(L)",
        compose_class="O(1)",
        description="4-byte exact Quartet-Free RLE1 action submonoid (beyond byte_len)",
    ),
    "rle_twotrack": SummaryAtom(
        name="rle_twotrack",
        category="rle1",
        eval_fn=lambda s: rle_twotrack_of_bytes(s.emitted_bytes),
        summary_bits=176,
        incremental_bytes=22.0,
        backing_cost_desc="none",
        construct_class="O(2L)",
        compose_class="O(1)",
        description="22-byte cut-cocycle 2-counter RLE1 normal form",
    ),
    "rle_fivecase": SummaryAtom(
        name="rle_fivecase",
        category="rle1",
        eval_fn=lambda s: rle_fivecase_of_bytes(s.emitted_bytes),
        summary_bits=416,
        incremental_bytes=52.0,
        backing_cost_desc="none",
        construct_class="O(5L)",
        compose_class="O(1)",
        description="52-byte 5-case RLE1 action table",
    ),
    "rle_hybrid_qf4_2t": SummaryAtom(
        name="rle_hybrid_qf4_2t",
        category="rle1",
        eval_fn=lambda s: rle_hybrid_of_bytes(s.emitted_bytes),
        summary_bits=32,  # 4 B fast path (+ 1 tag bit in flags), 22 B cold fallback (<0.1% on Wikidata)
        incremental_bytes=4.0,
        backing_cost_desc="cold fallback pool (22 B/quartet-containing segment; <0.1% on Wikidata)",
        construct_class="O(L)",
        compose_class="O(1)",
        description="Synthesized tagged-union RLE1 monoid: 4-byte QF4 fast path with O(1) lossless promotion to 22-byte 2-track NF",
    ),
}


@dataclass(frozen=True)
class SummarySchema:
    """A candidate summary representation consisting of an ordered tuple of grammar atoms."""

    atom_names: Tuple[str, ...]

    def __post_init__(self) -> None:
        for name in self.atom_names:
            if name not in ATOMS:
                raise KeyError(f"Unknown atom: {name}")

    @property
    def name(self) -> str:
        return "(" + ", ".join(self.atom_names) + ")"

    @property
    def summary_bits(self) -> int:
        return sum(ATOMS[a].summary_bits for a in self.atom_names)

    @property
    def packed_bytes(self) -> int:
        return (self.summary_bits + 7) // 8

    def evaluate(self, seg: TourSegment) -> Tuple[Any, ...]:
        return tuple(ATOMS[a].eval_fn(seg) for a in self.atom_names)
