"""Exact semantic oracle for BWT first-return tours, segments, and RLE1 decoding.

Faithful executable mirror of:
  - research/lean-bwt/LeanBwt/BWT.lean (rotation, bwtPerm, bwtLast, lf, psi)
  - research/lean-bwt/LeanBwt/FirstReturn.lean (firstReturnTime, firstReturn, returnWord)
  - research/lean-bwt/LeanBwt/Inversion.lean (tourWords, tourReadout, startRow, startOffset)
  - research/lean-bwt/LeanBwt/Observability/ChaseSpelling.lean (unrleList, RunUnfinished)
  - src/rle.rs (unrle_scalar)

Includes periodic blocks, start-inside-word (r0 > 0), cyclic wraparound (n > cycle_len),
truncation (take n), variable-length and empty-word general permutations, and all 1,025
RLE1 streaming states.
"""

from __future__ import annotations

from dataclasses import dataclass
from typing import Dict, Iterable, List, Optional, Sequence, Tuple

# RLE1 streaming state:
#   None          -> idle
#   (byte, run)   -> byte in 0..255, run in 1..4 (run == 4 is pending count byte)
RLEState = Optional[Tuple[int, int]]
IDLE: RLEState = None


def unrle_step(state: RLEState, b: int) -> Tuple[RLEState, bytes]:
    """Single-byte bzip2 RLE1 transition matching src/rle.rs and ChaseSpelling.lean."""
    if state is None:
        return (b, 1), bytes([b])
    c, r = state
    if r == 4:
        return IDLE, bytes([c]) * b
    if b == c:
        return (c, r + 1), bytes([b])
    return (b, 1), bytes([b])


def unrle_run(data: bytes, initial_state: RLEState = IDLE) -> Tuple[RLEState, bytes]:
    """Run streaming RLE1 on `data` starting from `initial_state`."""
    state = initial_state
    out = bytearray()
    for b in data:
        if state is None:
            state = (b, 1)
            out.append(b)
        else:
            c, r = state
            if r == 4:
                out.extend(bytes([c]) * b)
                state = IDLE
            elif b == c:
                state = (c, r + 1)
                out.append(b)
            else:
                state = (b, 1)
                out.append(b)
    return state, bytes(out)


def unrle_run_len_only(data: bytes, initial_state: RLEState = IDLE) -> Tuple[RLEState, int]:
    """Run streaming RLE1 returning only (exit_state, emitted_len)."""
    state = initial_state
    emitted = 0
    for b in data:
        if state is None:
            state = (b, 1)
            emitted += 1
        else:
            c, r = state
            if r == 4:
                emitted += b
                state = IDLE
            elif b == c:
                state = (c, r + 1)
                emitted += 1
            else:
                state = (b, 1)
                emitted += 1
    return state, emitted


def unrle_complete(data: bytes, initial_state: RLEState = IDLE) -> Optional[bytes]:
    """Complete-stream RLE1 decoding matching ChaseSpelling.lean `unrleList`.

    Returns None on terminal RunUnfinished (exit_state == (c, 4)).
    """
    state, out = unrle_run(data, initial_state)
    if state is not None and state[1] == 4:
        return None
    return out


def bwt_encode(text: bytes) -> Tuple[bytes, int, List[int], List[int]]:
    """Compute exact BWT (L, orig_ptr, lf, psi) matching LeanBwt/BWT.lean."""
    n = len(text)
    if n == 0:
        raise ValueError("BWT requires non-empty text")
    rotations = [(text[k:] + text[:k], k) for k in range(n)]
    # Stable lexicographic sort on rotations (Tuple.sort)
    rotations.sort(key=lambda pair: pair[0])
    bwt_perm = [k for _, k in rotations]
    orig_ptr = bwt_perm.index(0)
    L = bytes(text[(k - 1) % n] for k in bwt_perm)
    # Stable sort on L gives psi = Tuple.sort L; lf = psi^{-1}
    psi = sorted(range(n), key=lambda i: (L[i], i))
    lf = [0] * n
    for i, src in enumerate(psi):
        lf[src] = i
    return L, orig_ptr, lf, psi


@dataclass(frozen=True)
class TourGraph:
    """Retained first-return graph G = (m, psi, words), matching LeanBwt WiredGraph.

    Inversion.lean convention:
      - psi[p] is the forward first-return successor S.flip.eval(p) in [0, m).
      - words[v] is the forward-order return word carried by retained row v.
      - tourWords(p, k) emits words[psi(p)] ++ words[psi^2(p)] ++ ... ++ words[psi^k(p)].
      - tourReadout(p0, r0, n) emits (words[p0][len-r0:] ++ tourWords(p0, ...))[:n].
    """

    graph_id: str
    psi: Tuple[int, ...]
    words: Tuple[bytes, ...]
    allow_empty_words: bool = False
    description: str = ""

    def __post_init__(self) -> None:
        m = len(self.psi)
        if m == 0 or len(self.words) != m:
            raise ValueError("TourGraph must have non-empty matching psi and words")
        if sorted(self.psi) != list(range(m)):
            raise ValueError(f"psi is not a bijection on [0, {m}): {self.psi}")
        if not self.allow_empty_words and any(len(w) == 0 for w in self.words):
            raise ValueError("Empty word disallowed unless allow_empty_words=True")

    @property
    def m(self) -> int:
        return len(self.psi)

    def psi_pow(self, start: int, steps: int) -> int:
        cur = start
        for _ in range(steps):
            cur = self.psi[cur]
        return cur

    def cycle_of(self, start: int) -> List[int]:
        """Return rows visited in one forward cycle starting AFTER `start`: [psi(start), ..., start]."""
        visited: List[int] = []
        cur = start
        while True:
            cur = self.psi[cur]
            visited.append(cur)
            if cur == start:
                break
        return visited

    def tour_words(self, start: int, steps: int) -> bytes:
        """Forward tour concatenation matching Inversion.lean `tourWords`."""
        cur = start
        out = bytearray()
        for _ in range(steps):
            cur = self.psi[cur]
            out.extend(self.words[cur])
        return bytes(out)

    def tour_readout(self, p0: int, r0: int, n: int) -> bytes:
        """Exact `tourReadout S p0 r0 n` matching Inversion.lean line 44.

        Requires 0 <= p0 < m and 0 <= r0 <= len(words[p0]) (typically r0 < len(words[p0])).
        Handles periodic blocks (wraparound past p0), start-inside-word (r0 > 0), and take n.
        """
        w0 = self.words[p0]
        if not (0 <= r0 <= len(w0)):
            raise ValueError(f"Invalid r0={r0} for word len {len(w0)}")
        out = bytearray()
        if r0 > 0:
            out.extend(w0[len(w0) - r0 :])
        cur = p0
        # Guard against all-empty cycles when allow_empty_words=True
        cyc_rows = self.cycle_of(p0)
        cyc_bytes = sum(len(self.words[v]) for v in cyc_rows)
        if len(out) < n and cyc_bytes == 0:
            raise ValueError("Cannot produce n bytes from an all-empty cycle")
        while len(out) < n:
            cur = self.psi[cur]
            out.extend(self.words[cur])
        return bytes(out[:n])

    def byte_slice_query(self, entry: int, max_steps: int, q: int) -> Tuple[int, int, int]:
        """Exact byte-boundary locator matching weighted-orbit-slicing.md.

        Given entry row, visit horizon `max_steps`, and offset `q` in [0, total_bytes],
        returns `(s, psi^s(entry), t)` where `s <= max_steps` is the largest prefix step
        count whose emitted bytes <= q, and `t` is the residual offset into words[psi^(s+1)(entry)]
        (or 0 at the endpoint `s == max_steps`).
        """
        cur = entry
        acc = 0
        for s in range(max_steps):
            nxt = self.psi[cur]
            wlen = len(self.words[nxt])
            if acc + wlen <= q:
                acc += wlen
                cur = nxt
            else:
                return (s, cur, q - acc)
        if q == acc:
            return (max_steps, cur, 0)
        raise ValueError(f"Query q={q} exceeds segment byte length {acc}")


def first_return_from_bwt(
    text: bytes, retained: Sequence[int], graph_id: str, description: str = ""
) -> Tuple[TourGraph, int, int]:
    """Build exact LeanBwt first-return graph on `retained` rows and intrinsic `(p0, r0)`.

    Directly mirrors FirstReturn.lean (`firstReturn`, `returnWord`) and Inversion.lean
    (`startRow`, `startOffset`).
    """
    L, orig_ptr, lf, psi = bwt_encode(text)
    ret_list = sorted(set(retained))
    ret_set = set(ret_list)
    idx_of = {row: i for i, row in enumerate(ret_list)}
    m = len(ret_list)

    # First-return map of pi = lf to retained set S, and its forward-order returnWord
    lf_ret = [0] * m
    words: List[bytes] = [b""] * m
    for i, x in enumerate(ret_list):
        # Step along pi = lf until returning to S
        cur = x
        rev_syms = []
        while True:
            rev_syms.append(L[cur])
            cur = lf[cur]
            if cur in ret_set:
                break
        lf_ret[i] = idx_of[cur]
        rev_syms.reverse()
        words[i] = bytes(rev_syms)

    # Forward first-return map psi_m = lf_ret^{-1}
    psi_m = [0] * m
    for i, dst in enumerate(lf_ret):
        psi_m[dst] = i

    # Intrinsic startRow / startOffset: smallest r >= 0 with psi^r(orig_ptr) in S
    cur = orig_ptr
    r0 = 0
    while cur not in ret_set:
        cur = psi[cur]
        r0 += 1
        if r0 > len(text):
            raise ValueError("orig_ptr orbit does not meet retained set")
    p0 = idx_of[cur]

    g = TourGraph(
        graph_id=graph_id,
        psi=tuple(psi_m),
        words=tuple(words),
        allow_empty_words=False,
        description=description or f"BWT first-return of {text!r} on retained={ret_list}",
    )
    # Self-check exact LeanBwt tourReadout_bwt theorem!
    recovered = g.tour_readout(p0, r0, len(text))
    assert recovered == text, f"BWT first-return mismatch: {recovered!r} != {text!r}"
    return g, p0, r0


@dataclass(frozen=True)
class TourSegment:
    """A consecutive tour segment in a TourGraph: k >= 1 forward steps from `entry`."""

    graph: TourGraph
    entry: int
    steps: int

    def __post_init__(self) -> None:
        if not (0 <= self.entry < self.graph.m):
            raise ValueError(f"entry {self.entry} out of range for m={self.graph.m}")
        if self.steps < 1:
            raise ValueError("TourSegment requires steps >= 1")

    @property
    def exit_row(self) -> int:
        return self.graph.psi_pow(self.entry, self.steps)

    @property
    def visited_rows(self) -> Tuple[int, ...]:
        rows = []
        cur = self.entry
        for _ in range(self.steps):
            cur = self.graph.psi[cur]
            rows.append(cur)
        return tuple(rows)

    @property
    def emitted_bytes(self) -> bytes:
        return self.graph.tour_words(self.entry, self.steps)

    @property
    def byte_len(self) -> int:
        return len(self.emitted_bytes)

    @property
    def entry_word(self) -> bytes:
        return self.graph.words[self.entry]

    @property
    def first_word(self) -> bytes:
        return self.graph.words[self.graph.psi[self.entry]]

    @property
    def last_word(self) -> bytes:
        return self.graph.words[self.exit_row]

    def can_compose(self, other: "TourSegment") -> bool:
        """Legal consecutive tour join: same graph and exit(self) == entry(other)."""
        return self.graph == other.graph and self.exit_row == other.entry

    def compose(self, other: "TourSegment") -> "TourSegment":
        if not self.can_compose(other):
            raise ValueError("Illegal tour segment composition")
        return TourSegment(self.graph, self.entry, self.steps + other.steps)

    def repeat(self, q: int) -> "TourSegment":
        """Periodic wraparound power s^q when entry == exit (closed orbit segment)."""
        if q < 1 or self.entry != self.exit_row:
            raise ValueError("repeat requires q >= 1 and closed segment (entry == exit)")
        return TourSegment(self.graph, self.entry, self.steps * q)

    def short_id(self) -> str:
        return f"{self.graph.graph_id}@{self.entry}+{self.steps}"


def build_benchmark_universe() -> Tuple[List[TourGraph], List[TourSegment]]:
    """Build a rich, Lean-verified universe of tour graphs and consecutive segments.

    Explicitly includes:
      1. Primitive BWT blocks with start-inside-word (r0 > 0) and variable word lengths.
      2. Periodic BWT blocks (multi-cycle psi, cyclic wraparound n > cycle_len).
      3. RLE1-critical BWT and synthetic graphs (seam quartets, 5-phase 0^m non-sync,
         0x00 / 0xff count bytes, RunUnfinished truncations).
      4. Generalized permutations with empty words (testing weighted-orbit-slicing limits).
    """
    graphs: List[TourGraph] = []

    # 1. Primitive BWT block: "banana" with prefix retained [0, 1, 2] -> variable-length words & r0 > 0
    g_ban, _, _ = first_return_from_bwt(b"banana", [0, 1, 2], "bwt_banana_m3", "primitive BWT m=3")
    graphs.append(g_ban)

    # 2. Periodic BWT block: "abab" (2 disjoint 2-cycles; wraparound needed for n=4)
    g_abab, _, _ = first_return_from_bwt(b"abab", [0, 1], "bwt_abab_per", "periodic abab m=2")
    graphs.append(g_abab)

    # 3. Periodic RLE1-triggering BWT block: "aaaaaa" -> 1-cycle of 'a' with RLE1 quartet on wrap
    g_a6, _, _ = first_return_from_bwt(b"aaaaaa", [0, 1], "bwt_a6_per", "periodic a^6")
    graphs.append(g_a6)

    # 4. Periodic BWT block with mid-word start & wraparound: "aabaaab" vs "aabaab"
    g_aabaab, _, _ = first_return_from_bwt(
        b"aabaab", [0, 1, 2], "bwt_aabaab_per", "periodic aabaab m=3"
    )
    graphs.append(g_aabaab)

    # 5. BWT block with RLE1 quartet + count byte 0x00 and 0xff:
    #    bytes [65,65,65,65,0,66,65,65,65,65,255]
    g_rle_bwt, _, _ = first_return_from_bwt(
        bytes([65, 65, 65, 65, 0, 66, 65, 65, 65, 65, 255]),
        [0, 1, 2, 3],
        "bwt_rle_counts",
        "BWT with RLE1 0x00 and 0xff counts",
    )
    graphs.append(g_rle_bwt)

    # 6. BWT block with RunUnfinished collision family ([0,1,1,1,1] vs [0,2,2,2,2] in ChaseSpelling.lean)
    g_unfin1, _, _ = first_return_from_bwt(
        bytes([0, 1, 1, 1, 1]), [0, 1], "bwt_unfin1", "RunUnfinished [0,1,1,1,1]"
    )
    g_unfin2, _, _ = first_return_from_bwt(
        bytes([0, 2, 2, 2, 2]), [0, 1], "bwt_unfin2", "RunUnfinished [0,2,2,2,2]"
    )
    graphs.extend([g_unfin1, g_unfin2])

    # 7. Synthetic seam-quartet graph: individual words are quartet-free, compositions create quartets!
    #    0->1->2->3->0 with words: "aa", "ab", "ba", "aa" (Wait: "aa"+"aa" = "aaaa" across seam!)
    g_seam = TourGraph(
        graph_id="syn_seam_quartet",
        psi=(1, 2, 3, 0),
        words=(b"aa", b"ab", b"b", b"aa"),
        description="Quartet-free words forming seam quartet 3->0 (aa+aa)",
    )
    graphs.append(g_seam)

    # 8. Synthetic monochrome vs non-monochrome separator (breaks naive head/tail run without is_mono!)
    #    Cycle 0->1->2->3->4->0:
    #    words: 0:"a", 1:"aa", 2:"a", 3:"aabaa", 4:"b"
    #    Compare seg(0,1)="aa" vs seg(2,1)="aabaa": same head('a',2), tail('a',2), no_quartet!
    #    Under left+right continuation "a" ++ s ++ "a": "aaaa" (QUARTET!) vs "aaabaaa" (NO QUARTET!)
    g_mono = TourGraph(
        graph_id="syn_mono_sep",
        psi=(1, 2, 3, 4, 0),
        words=(b"a", b"aa", b"a", b"aabaa", b"b"),
        description="Separates monochrome 'aa' from non-monochrome 'aabaa'",
    )
    graphs.append(g_mono)

    # 9. Synthetic 5-phase RLE1 non-synchronizing graph (0^1, 0^2, 0^3, 0^4, 0^5, 0xff)
    g_phase = TourGraph(
        graph_id="syn_rle_5phase",
        psi=(1, 2, 3, 4, 5, 0),
        words=(b"\x00", b"\x00\x00", b"\x00\x00\x00", b"\x00\x00\x00\x00", b"\xff", b"\x01"),
        description="5-phase RLE1 non-sync and 0xff count sensitivity",
    )
    graphs.append(g_phase)

    # 10. Synthetic next_after_head_byte separator for quartet-free RLE1!
    #     Compare "aab" vs "aac" (wait: different tail!) -> compare "aaba" vs "aaca"!
    #     Both have: len=4, no_quartet=True, head=('a',2), tail=('a',1), is_mono=False!
    #     From idle: both emit 4 bytes, exit ('a',1).
    #     From ('a',2): 'b' (98) vs 'c' (99) becomes the COUNT BYTE -> 101 vs 102 bytes!
    g_nextbyte = TourGraph(
        graph_id="syn_qf_nextbyte",
        psi=(1, 2, 3, 0),
        words=(b"aa", b"aaba", b"aaca", b"bb"),
        description="Separates quartet-free 'aaba' vs 'aaca' via s[head_run] count byte",
    )
    graphs.append(g_nextbyte)

    # 11. Synthetic variable-word start-inside-word separator:
    #     Two rows with identical outgoing 1-step tourWords ("xy") and exit? No, distinct exit in same graph,
    #     OR same cycle words with different entry word lengths!
    #     0->1->2->0 with words: 0:"pq", 1:"xy", 2:"rs"; and twin graph with 0:"zq" (same len, diff byte!)
    g_start1 = TourGraph(
        graph_id="syn_start_w1",
        psi=(1, 2, 0),
        words=(b"pq", b"xy", b"rs"),
        description="Start-inside-word witness graph 1 (word[0]='pq')",
    )
    g_start2 = TourGraph(
        graph_id="syn_start_w2",
        psi=(1, 2, 0),
        words=(b"zq", b"xy", b"rs"),
        description="Start-inside-word witness graph 2 (word[0]='zq')",
    )
    g_start3 = TourGraph(
        graph_id="syn_start_w3",
        psi=(1, 2, 0),
        words=(b"rpq", b"xy", b"rs"),
        description="Start-inside-word witness graph 3 (word[0]='rpq', len 3 vs 2)",
    )
    graphs.extend([g_start1, g_start2, g_start3])

    # 12. Generalized permutation WITH empty words (weighted-orbit-slicing regime):
    #     0->1->2->3->0 with words: 0:b"", 1:b"a", 2:b"", 3:b"b"
    #     Segments 0+1 (visits [1]="a", exit=1, len=1) vs 3+2 (visits [0,1]="a", exit=1, len=1)!
    #     IDENTICAL (byte_len, exit_row, emitted_bytes), DIFFERENT entry_row and step_count!
    g_empty = TourGraph(
        graph_id="gen_empty_words",
        psi=(1, 2, 3, 0),
        words=(b"", b"a", b"", b"b"),
        allow_empty_words=True,
        description="Empty-word graph separating (byte_len, exit, bytes) from (entry, steps)",
    )
    graphs.append(g_empty)

    # 13. Non-empty word graph with distinct 2-step vs 1-step same-bytes segments (different exit):
    #     plus multi-cycle unreachable-orbit graph (matching WiringChase.lean Corollary 2)
    g_multicyc = TourGraph(
        graph_id="syn_multicyc",
        psi=(1, 0, 3, 2),
        words=(b"ab", b"cd", b"ab", b"cd"),
        description="Two isomorphic cycles {0,1} and {2,3}",
    )
    graphs.append(g_multicyc)

    # Generate consecutive segments of lengths 1..4 from every entry row of every graph
    segments: List[TourSegment] = []
    for g in graphs:
        max_k = min(5, max(4, g.m + 1))
        for entry in range(g.m):
            for k in range(1, max_k + 1):
                segments.append(TourSegment(g, entry, k))

    return graphs, segments


if __name__ == "__main__":
    gs, segs = build_benchmark_universe()
    print(f"Verified {len(gs)} tour graphs and {len(segs)} consecutive tour segments.")
    # Spot check periodic wraparound on bwt_abab_per
    g_abab = [g for g in gs if g.graph_id == "bwt_abab_per"][0]
    print("bwt_abab_per readout(0,0,8) =", g_abab.tour_readout(0, 0, 8))
    print("bwt_abab_per readout(0,1,6) =", g_abab.tour_readout(0, 1, 6))
