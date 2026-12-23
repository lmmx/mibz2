"""Whole-array bulk-operation DSL for Pass 1 -> induction (+ wiring inputs).

Implements the exact design of docs/journal/2026-12-20-bulk-operation-synthesis.md §8:
- Three-state capability lattice: FusionState = {Closed, RunStream, RunStreamWithThinOrder}.
- Whole-array primitives (unfused) + explicit fused primitives + open-stream combinators.
- Executable reference semantics over concrete BlockInput objects, matching LeanBwt.RankGaps
  and LeanBwt.Observability.Pass1Induction (zero-width gaps preserved explicitly).
- Static declaration of each primitive's required inputs, outputs, and FusionState transition.
"""
from __future__ import annotations

from dataclasses import dataclass
from enum import IntEnum
from typing import Any, Callable

from blocks import BlockInput, runs_of


class FusionState(IntEnum):
    Closed = 0
    RunStream = 1
    RunStreamWithThinOrder = 2

    def dominates(self, other: FusionState) -> bool:
        """True iff self offers every fusion capability of other."""
        return int(self) >= int(other)


# ---------- Canonical executable data structures ----------

# Piece: (pos, byte, width, keep)
Piece = tuple[int, int, int, bool]
# Strip: (pos, thin_before, byte, width)
Strip = tuple[int, int, int, int]
# CompactStrip: (thin_before, byte, node_id)
CompactStrip = tuple[int, int, int]
# Node: (is_gap, side_or_byte, width, strip_or_id)
Node = tuple[bool, int, int, int]


def _bucket_base(counts: dict[int, int], c: int) -> int:
    return sum(v for k, v in counts.items() if k < c)


def _prefix_dict(counts: dict[int, int], keys: set[int] | None = None) -> dict[int, int]:
    all_keys = sorted(set(counts) | (keys or set()))
    acc = 0
    out: dict[int, int] = {}
    for c in all_keys:
        out[c] = acc
        acc += counts.get(c, 0)
    return out


def _canon_dict(d: dict[int, int]) -> tuple[tuple[int, int], ...]:
    return tuple(sorted((k, v) for k, v in d.items() if v != 0))


def _dict_from_canon(t: tuple[tuple[int, int], ...]) -> dict[int, int]:
    return dict(t)


def split_pieces(runs: tuple[tuple[int, int], ...], primary: int, limit: int) -> tuple[Piece, ...]:
    """Exact mirror of LeanBwt.RankGaps.split."""
    out: list[Piece] = []
    pos = 0
    for c, w in runs:
        if w <= limit:
            out.append((pos, c, w, True))
        elif pos <= primary < pos + w:
            if pos < primary:
                out.append((pos, c, primary - pos, False))
            out.append((primary, c, 1, True))
            if primary + 1 < pos + w:
                out.append((primary + 1, c, pos + w - primary - 1, False))
        else:
            out.append((pos, c, w, False))
        pos += w
    return tuple(out)


def hist_from_pieces(
    pieces: tuple[Piece, ...],
) -> tuple[tuple[tuple[int, int], ...], tuple[tuple[int, int], ...], tuple[tuple[int, int], ...], int]:
    thin: dict[int, int] = {}
    thick: dict[int, int] = {}
    thick_rows: dict[int, int] = {}
    m = 0
    for _pos, c, w, keep in pieces:
        if keep:
            thin[c] = thin.get(c, 0) + w
            m += w
        else:
            thick[c] = thick.get(c, 0) + 1
            thick_rows[c] = thick_rows.get(c, 0) + w
    return _canon_dict(thin), _canon_dict(thick), _canon_dict(thick_rows), m


def mark_from_pieces(pieces: tuple[Piece, ...], primary: int) -> tuple[int, int, int]:
    m = 0
    mark = 0
    mark_byte = 0
    for pos, c, w, keep in pieces:
        if keep:
            if pos <= primary < pos + w:
                mark = m + (primary - pos)
                mark_byte = c
            m += w
    return (m, mark, mark_byte)


def thin_queues_from_pieces(pieces: tuple[Piece, ...]) -> tuple[tuple[int, tuple[int, ...]], ...]:
    qs: dict[int, list[int]] = {}
    m = 0
    for _pos, c, w, keep in pieces:
        if keep:
            lst = qs.setdefault(c, [])
            lst.extend(range(m, m + w))
            m += w
    return tuple((c, tuple(qs[c])) for c in sorted(qs))


def thin_queues_from_thin_runs(thin_runs: tuple[tuple[int, int], ...]) -> tuple[tuple[int, tuple[int, ...]], ...]:
    qs: dict[int, list[int]] = {}
    m = 0
    for c, w in thin_runs:
        lst = qs.setdefault(c, [])
        lst.extend(range(m, m + w))
        m += w
    return tuple((c, tuple(qs[c])) for c in sorted(qs))


def strips_and_dom_gaps_from_pieces(
    pieces: tuple[Piece, ...], n: int
) -> tuple[tuple[Strip, ...], tuple[int, ...]]:
    thin: dict[int, int] = {}
    strips: list[Strip] = []
    dom_gaps: list[int] = []
    cur_gap = 0
    for pos, c, w, keep in pieces:
        if keep:
            thin[c] = thin.get(c, 0) + w
            cur_gap += w
        else:
            dom_gaps.append(cur_gap)
            cur_gap = 0
            strips.append((pos, thin.get(c, 0), c, w))
    dom_gaps.append(cur_gap)
    assert sum(dom_gaps) + sum(s[3] for s in strips) == n
    return tuple(strips), tuple(dom_gaps)


def build_arena_from_strips_rank(
    n: int,
    m: int,
    thin_canon: tuple[tuple[int, int], ...],
    strips: tuple[Strip, ...],
) -> tuple[Any, ...]:
    """Canonical arena representation matching LeanBwt.RankGaps.arena & Pass1Induction.buildAuxLists.

    Every node carries a shared logical ID across BOTH `top` and `bot`:
      - ("s", i): thick strip i in domain order
      - ("d", k): k-th nonempty domain gap (0-based)
      - ("i", k): k-th nonempty image gap (0-based)
    top = img_gaps ++ dom_items (total width m + n)
    bot = dom_gaps ++ img_items (total width m + n)
    """
    thin_dict = _dict_from_canon(thin_canon)
    dom_items: list[tuple[tuple[str, int], int]] = []
    dom_gaps_only: list[tuple[tuple[str, int], int]] = []
    dg_id = 0
    x = 0
    for i, (pos, _tb, c, w) in enumerate(strips):
        if x < pos:
            g = (("d", dg_id), pos - x)
            dg_id += 1
            dom_items.append(g)
            dom_gaps_only.append(g)
        dom_items.append((("s", i), w))
        x = pos + w
    if x < n:
        g = (("d", dg_id), n - x)
        dom_items.append(g)
        dom_gaps_only.append(g)

    img_pairs: list[tuple[int, int, int, int]] = []
    for i, (_pos, tb, c, w) in enumerate(strips):
        img_pairs.append((c, i, _bucket_base(thin_dict, c) + tb, w))
    img_pairs.sort(key=lambda t: (t[0], t[1]))

    img_items: list[tuple[tuple[str, int], int]] = []
    img_gaps_only: list[tuple[tuple[str, int], int]] = []
    ig_id = 0
    x = 0
    for _c, i, rank, w in img_pairs:
        if x < rank:
            g = (("i", ig_id), rank - x)
            ig_id += 1
            img_items.append(g)
            img_gaps_only.append(g)
        img_items.append((("s", i), w))
        x = rank
    if x < m:
        g = (("i", ig_id), m - x)
        img_items.append(g)
        img_gaps_only.append(g)

    top = tuple(img_gaps_only + dom_items)
    bot = tuple(dom_gaps_only + img_items)
    strip_syms = tuple(s[2] for s in strips)
    return (top, bot, strip_syms)


def build_arena_classic_abs(
    n: int,
    thin_canon: tuple[tuple[int, int], ...],
    thick_rows_canon: tuple[tuple[int, int], ...],
    strips: tuple[Strip, ...],
) -> tuple[Any, ...]:
    """Absolute-position 3-pass arena (matches RankGaps.arena(false, ps))."""
    thin = _dict_from_canon(thin_canon)
    trows = _dict_from_canon(thick_rows_canon)
    all_cnt = {c: thin.get(c, 0) + trows.get(c, 0) for c in set(thin) | set(trows)}
    first = _prefix_dict(all_cnt)
    thick_seen: dict[int, int] = {}
    abs_strips: list[tuple[int, int, int, int]] = []
    for pos, tb, c, w in strips:
        to = first.get(c, 0) + tb + thick_seen.get(c, 0)
        thick_seen[c] = thick_seen.get(c, 0) + w
        abs_strips.append((pos, to, c, w))

    dom_items: list[tuple[tuple[str, int], int]] = []
    dom_gaps_only: list[tuple[tuple[str, int], int]] = []
    dg_id = 0
    x = 0
    for i, (pos, _to, _c, w) in enumerate(abs_strips):
        if x < pos:
            g = (("d", dg_id), pos - x)
            dg_id += 1
            dom_items.append(g)
            dom_gaps_only.append(g)
        dom_items.append((("s", i), w))
        x = pos + w
    if x < n:
        g = (("d", dg_id), n - x)
        dom_items.append(g)
        dom_gaps_only.append(g)

    img_order = sorted(range(len(abs_strips)), key=lambda i: (abs_strips[i][2], i))
    img_items: list[tuple[tuple[str, int], int]] = []
    img_gaps_only: list[tuple[tuple[str, int], int]] = []
    ig_id = 0
    x = 0
    for i in img_order:
        _pos, to, _c, w = abs_strips[i]
        if x < to:
            g = (("i", ig_id), to - x)
            ig_id += 1
            img_items.append(g)
            img_gaps_only.append(g)
        img_items.append((("s", i), w))
        x = to + w
    if x < n:
        g = (("i", ig_id), n - x)
        img_items.append(g)
        img_gaps_only.append(g)

    top = tuple(img_gaps_only + dom_items)
    bot = tuple(dom_gaps_only + img_items)
    strip_syms = tuple(s[2] for s in strips)
    return (top, bot, strip_syms)


def assemble_arena_from_dom_img(
    dom_gaps: tuple[int, ...],
    img_gaps: tuple[int, ...],
    strip_syms: tuple[int, ...],
    strip_widths: tuple[int, ...],
    img_order: tuple[int, ...],
) -> tuple[Any, ...]:
    """Build canonical shared-ID arena from explicit zero-preserving gap lists."""
    dom_items: list[tuple[tuple[str, int], int]] = []
    dom_gaps_only: list[tuple[tuple[str, int], int]] = []
    dg_id = 0
    for i, g in enumerate(dom_gaps):
        if g > 0:
            node = (("d", dg_id), g)
            dg_id += 1
            dom_items.append(node)
            dom_gaps_only.append(node)
        if i < len(strip_syms):
            dom_items.append((("s", i), strip_widths[i]))

    img_items: list[tuple[tuple[str, int], int]] = []
    img_gaps_only: list[tuple[tuple[str, int], int]] = []
    ig_id = 0
    for pos, g in enumerate(img_gaps):
        if g > 0:
            node = (("i", ig_id), g)
            ig_id += 1
            img_items.append(node)
            img_gaps_only.append(node)
        if pos < len(img_order):
            sid = img_order[pos]
            img_items.append((("s", sid), strip_widths[sid]))

    return (tuple(img_gaps_only + dom_items), tuple(dom_gaps_only + img_items), strip_syms)


def elim_from_arena(
    arena: tuple[Any, ...],
    target_m: int,
) -> tuple[tuple[tuple[int, tuple[int, ...]], ...], tuple[tuple[int, tuple[int, ...]], ...]]:
    """Exact WordIET right-end elimination matching LeanBwt/Elimination.lean:162-189.

    Returns (induced_map, final_top_bands), where:
      - induced_map[r] = (flip_eval(r), wordAt(r)) for each retained row r in 0..target_m
      - final_top_bands = ((width, word), ...) in surviving top order.
    """
    top_spec, bot_spec, strip_syms = arena
    width: dict[tuple[str, int], int] = {}
    word: dict[tuple[str, int], tuple[int, ...]] = {}
    top: list[tuple[str, int]] = []
    bot: list[tuple[str, int]] = []
    for nid, w in top_spec:
        top.append(nid)
        width[nid] = w
        word[nid] = (strip_syms[nid[1]],) if nid[0] == "s" else ()
    for nid, w in bot_spec:
        bot.append(nid)
        width[nid] = w
        if nid not in word:
            word[nid] = (strip_syms[nid[1]],) if nid[0] == "s" else ()

    def insert_after(xs: list[tuple[str, int]], target: tuple[str, int], elem: tuple[str, int]) -> list[tuple[str, int]]:
        pos = xs.index(target)
        return xs[: pos + 1] + [elem] + xs[pos + 1 :]

    total = sum(width[u] for u in top)
    while total > target_m and top and bot:
        x = top[-1]
        y = bot[-1]
        wx = width[x]
        wy = width[y]
        w_new = word[x] + word[y]
        if x == y:
            top.pop()
            bot.pop()
            total -= wx
        elif wx < wy:
            top = insert_after(top[:-1], y, x)
            width[y] = wy - wx
            word[x] = w_new
            total -= wx
        elif wy < wx:
            bot = insert_after(bot[:-1], x, y)
            width[x] = wx - wy
            word[y] = w_new
            total -= wy
        else:
            top_dl = top[:-1]
            pos = top_dl.index(y)
            top_dl[pos] = x
            top = top_dl
            bot.pop()
            word[x] = w_new
            total -= wx

    # Project surviving WordIET (totalWidth == target_m) to its functional view on 0..target_m
    top_starts: dict[tuple[str, int], int] = {}
    acc = 0
    for u in top:
        top_starts[u] = acc
        acc += width[u]
    assert acc == target_m, f"expected surviving width {target_m}, got {acc}"

    def locate(seq: list[tuple[str, int]], k: int) -> tuple[tuple[str, int], int]:
        pos = 0
        for u in seq:
            wu = width[u]
            if k < pos + wu:
                return u, k - pos
            pos += wu
        raise AssertionError(f"row {k} out of range {pos}")

    induced_map: list[tuple[int, tuple[int, ...]]] = []
    for k in range(target_m):
        ub, off = locate(bot, k)
        dst = top_starts[ub] + off
        ut, _ = locate(top, k)
        induced_map.append((dst, word[ut]))
    final_bands = tuple((width[u], word[u]) for u in top)
    return tuple(induced_map), final_bands


def elim_trace_of_arena(arena: tuple[Any, ...], target_m: int) -> tuple[str, ...]:
    """Return the exact step-kind trace matching Pass1Induction.lean `elimTraceFuel`."""
    top_spec, bot_spec, strip_syms = arena
    width: dict[tuple[str, int], int] = {}
    top: list[tuple[str, int]] = []
    bot: list[tuple[str, int]] = []
    for nid, w in top_spec:
        top.append(nid)
        width[nid] = w
    for nid, w in bot_spec:
        bot.append(nid)
        width[nid] = w

    def insert_after(xs: list[tuple[str, int]], target: tuple[str, int], elem: tuple[str, int]) -> list[tuple[str, int]]:
        pos = xs.index(target)
        return xs[: pos + 1] + [elem] + xs[pos + 1 :]

    trace: list[str] = []
    total = sum(width[u] for u in top)
    while total > target_m and top and bot:
        x = top[-1]
        y = bot[-1]
        wx = width[x]
        wy = width[y]
        if x == y:
            trace.append("sc")
            top.pop()
            bot.pop()
            total -= wx
        elif wx < wy:
            trace.append("bw")
            top = insert_after(top[:-1], y, x)
            width[y] = wy - wx
            total -= wx
        elif wy < wx:
            trace.append("tw")
            bot = insert_after(bot[:-1], x, y)
            width[x] = wx - wy
            total -= wy
        else:
            trace.append("eq")
            top_dl = top[:-1]
            top_dl[top_dl.index(y)] = x
            top = top_dl
            bot.pop()
            total -= wx
    return tuple(trace)


def elim_from_gap_profile_naive(
    dom_gaps: tuple[int, ...],
    img_gaps: tuple[int, ...],
    strip_syms: tuple[int, ...],
    strip_widths: tuple[int, ...],
    img_order: tuple[int, ...],
    target_m: int,
) -> tuple[tuple[tuple[int, tuple[int, ...]], ...], tuple[tuple[int, tuple[int, ...]], ...]]:
    """Construct shared-ID arena from explicit zero-preserving gap profile and eliminate."""
    arena = assemble_arena_from_dom_img(dom_gaps, img_gaps, strip_syms, strip_widths, img_order)
    return elim_from_arena(arena, target_m)


# ---------- DSL Primitives & State ----------

@dataclass(frozen=True)
class OpSpec:
    name: str
    requires: frozenset[str]
    produces: frozenset[str]
    # Required minimum input FusionState (None = any state accepted)
    min_in_state: FusionState | None
    # Static output FusionState transition (if None, preserves input FusionState)
    out_state: FusionState | None
    # Executable semantics: (block, state_env) -> dict of produced values
    exec_fn: Callable[[BlockInput, dict[str, Any]], dict[str, Any]]
    # Deletes/fuses description for reporting
    category: str  # "unfused", "fused", "stream", "barrier"
    note: str = ""
    # Optional exact-primitive replacement: if a stream op is used standalone, its cost is base;
    # if paired, prices.py assigns the exact measured fused cost with zero percentage discounts.
    forbids: frozenset[str] = frozenset()


def _exec_rle_decode(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"ColL": b.col}


def _exec_rle_encode(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"RawRuns": runs_of(env["ColL"])}


def _exec_split_primary(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"Pieces": split_pieces(env["RawRuns"], b.primary, b.limit)}


def _exec_hist_all(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    tn, th, tr, m = hist_from_pieces(env["Pieces"])
    mk = mark_from_pieces(env["Pieces"], b.primary)
    return {"ThinHist": tn, "ThickHist": th, "ThickRowsHist": tr, "Mark": mk}


def _exec_prefix_thin(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"ThinPrefix": _canon_dict(_prefix_dict(_dict_from_canon(env["ThinHist"])))}


def _exec_prefix_thick(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"ThickPrefix": _canon_dict(_prefix_dict(_dict_from_canon(env["ThickHist"])))}


def _exec_prefix_all(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    tn = _dict_from_canon(env["ThinHist"])
    tr = _dict_from_canon(env["ThickRowsHist"])
    all_c = {c: tn.get(c, 0) + tr.get(c, 0) for c in set(tn) | set(tr)}
    return {"AllPrefix": _canon_dict(_prefix_dict(all_c))}


def _exec_filter_thin_runs(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    tr = tuple((c, w) for _pos, c, w, keep in env["Pieces"] if keep)
    return {"ThinRuns": tr}


def _exec_filter_strips(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    strips, _ = strips_and_dom_gaps_from_pieces(env["Pieces"], b.n)
    return {"StripsRank": strips}


def _exec_seg_scan_dom_gaps(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    strips = env["StripsRank"]
    gaps: list[int] = []
    x = 0
    for pos, _tb, _c, w in strips:
        gaps.append(pos - x)
        x = pos + w
    gaps.append(b.n - x)
    return {"DomGaps": tuple(gaps)}


def _exec_counting_sort_strips_rank(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    thin_pref = _dict_from_canon(env["ThinPrefix"])
    thin_hist = _dict_from_canon(env["ThinHist"]) if "ThinHist" in env else {}
    strips = env["StripsRank"]
    pairs = []
    for i, (_pos, tb, c, _w) in enumerate(strips):
        bc = thin_pref[c] if c in thin_pref else _bucket_base(thin_hist, c)
        pairs.append((c, i, bc + tb))
    pairs.sort(key=lambda t: (t[0], t[1]))
    img = tuple((rank, i + 1) for _c, i, rank in pairs)
    return {"ImagePairsRank": img}


def _exec_counting_sort_strips_abs(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    strips = env["StripsRank"]
    order = tuple(sorted(range(len(strips)), key=lambda i: (strips[i][2], i)))
    return {"ImageOrderAbs": order}


def _exec_scatter_thin_outq(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"ThinQueues": thin_queues_from_pieces(env["Pieces"])}


def _exec_scatter_thin_flatq(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {"ThinQueues": thin_queues_from_thin_runs(env["ThinRuns"])}


def _exec_build_arena_rank(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    m = env["Mark"][0]
    arena = build_arena_from_strips_rank(b.n, m, env["ThinHist"], env["StripsRank"])
    return {"Arena": arena}


def _exec_build_arena_classic(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    arena = build_arena_classic_abs(b.n, env["ThinHist"], env["ThickRowsHist"], env["StripsRank"])
    return {"Arena": arena}


def _exec_build_arena_from_dom_and_img(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    strips = env["StripsRank"]
    m = env["Mark"][0]
    dom_gaps = env["DomGaps"]
    img_pairs = env["ImagePairsRank"]
    img_gaps: list[int] = []
    x = 0
    for rank, _nid in img_pairs:
        img_gaps.append(rank - x)
        x = rank
    img_gaps.append(m - x)
    img_order = tuple(nid - 1 for _rank, nid in img_pairs)
    strip_syms = tuple(s[2] for s in strips)
    strip_widths = tuple(s[3] for s in strips)
    return {"Arena": assemble_arena_from_dom_img(dom_gaps, tuple(img_gaps), strip_syms, strip_widths, img_order)}


def _exec_build_lf(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    col = env["ColL"]
    cnt: dict[int, int] = {}
    for c in col:
        cnt[c] = cnt.get(c, 0) + 1
    cur = _prefix_dict(cnt)
    lf: list[int] = []
    for c in col:
        lf.append(cur[c])
        cur[c] += 1
    return {"LF": tuple(lf)}


def _exec_dom_nodes_compact(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    ps = split_pieces(b.runs, b.primary, b.limit)
    strips, dom_gaps = strips_and_dom_gaps_from_pieces(ps, b.n)
    tn, th, _tr, _m = hist_from_pieces(ps)
    mk = mark_from_pieces(ps, b.primary)
    compact = tuple((tb, c, i) for i, (_pos, tb, c, _w) in enumerate(strips))
    dom_nodes = (dom_gaps, tuple((s[2], s[3]) for s in strips))
    return {"DomNodes": dom_nodes, "CompactStrips": compact, "ThinHist": tn, "ThickHist": th, "Mark": mk}


def _exec_dom_nodes_buckets(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    ps = split_pieces(b.runs, b.primary, b.limit)
    strips, dom_gaps = strips_and_dom_gaps_from_pieces(ps, b.n)
    tn, _th, _tr, _m = hist_from_pieces(ps)
    mk = mark_from_pieces(ps, b.primary)
    buckets: dict[int, list[tuple[int, int]]] = {}
    for i, (_pos, tb, c, _w) in enumerate(strips):
        buckets.setdefault(c, []).append((tb, i))
    b_canon = tuple((c, tuple(buckets[c])) for c in sorted(buckets))
    dom_nodes = (dom_gaps, tuple((s[2], s[3]) for s in strips))
    return {"DomNodes": dom_nodes, "ByteBuckets": b_canon, "ThinHist": tn, "Mark": mk}


def _exec_close_arena_compact(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    dom_gaps, strip_sw = env["DomNodes"]
    compact = env["CompactStrips"]
    thin_dict = _dict_from_canon(env["ThinHist"])
    m = env["Mark"][0]
    pairs = [(c, i, _bucket_base(thin_dict, c) + tb) for tb, c, i in compact]
    pairs.sort(key=lambda t: (t[0], t[1]))
    img_pairs = [(rank, i + 1) for _c, i, rank in pairs]
    return _assemble_arena_from_dom_and_img(dom_gaps, strip_sw, img_pairs, m)


def _exec_close_arena_buckets(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    dom_gaps, strip_sw = env["DomNodes"]
    buckets = env["ByteBuckets"]
    thin_dict = _dict_from_canon(env["ThinHist"])
    m = env["Mark"][0]
    img_pairs: list[tuple[int, int]] = []
    for c, lst in buckets:
        bc = _bucket_base(thin_dict, c)
        for tb, i in lst:
            img_pairs.append((bc + tb, i + 1))
    return _assemble_arena_from_dom_and_img(dom_gaps, strip_sw, img_pairs, m)


def _assemble_arena_from_dom_and_img(
    dom_gaps: tuple[int, ...],
    strip_sw: tuple[tuple[int, int], ...],
    img_pairs: list[tuple[int, int]],
    m: int,
) -> dict[str, Any]:
    img_gaps: list[int] = []
    x = 0
    for rank, _nid in img_pairs:
        img_gaps.append(rank - x)
        x = rank
    img_gaps.append(m - x)
    img_order = tuple(nid - 1 for _rank, nid in img_pairs)
    strip_syms = tuple(s[0] for s in strip_sw)
    strip_widths = tuple(s[1] for s in strip_sw)
    return {"Arena": assemble_arena_from_dom_img(dom_gaps, tuple(img_gaps), strip_syms, strip_widths, img_order)}


def _exec_pass1_shipped(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    ps = split_pieces(b.runs, b.primary, b.limit)
    strips, _ = strips_and_dom_gaps_from_pieces(ps, b.n)
    tn, th, tr, _m = hist_from_pieces(ps)
    mk = mark_from_pieces(ps, b.primary)
    tq = thin_queues_from_pieces(ps)
    return {"StripsRank": strips, "ThinHist": tn, "ThickHist": th, "ThickRowsHist": tr, "Mark": mk, "ThinQueues": tq}


def _exec_stream_gap_profile(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    ps = split_pieces(b.runs, b.primary, b.limit)
    strips, dom_gaps = strips_and_dom_gaps_from_pieces(ps, b.n)
    tn, th, _tr, _m = hist_from_pieces(ps)
    mk = mark_from_pieces(ps, b.primary)
    return {"StripsRank": strips, "DomGaps": dom_gaps, "ThinHist": tn, "ThickHist": th, "Mark": mk}


def _exec_stream_attach_outq(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    ps = split_pieces(b.runs, b.primary, b.limit)
    return {"ThinQueues": thin_queues_from_pieces(ps)}


def _exec_stream_attach_thin_runs(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    ps = split_pieces(b.runs, b.primary, b.limit)
    tr = tuple((c, w) for _pos, c, w, keep in ps if keep)
    return {"ThinRuns": tr}


def _exec_fused_gap_and_outq(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    out = _exec_stream_gap_profile(b, env)
    out.update(_exec_stream_attach_outq(b, env))
    return out


def _exec_fused_dom_compact_and_outq(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    out = _exec_dom_nodes_compact(b, env)
    out.update(_exec_stream_attach_outq(b, env))
    return out


def _exec_fused_dom_buckets_and_outq(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    out = _exec_dom_nodes_buckets(b, env)
    out.update(_exec_stream_attach_outq(b, env))
    return out


def _exec_elim_and_seal(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    m = env["Mark"][0]
    induced_map, _bands = elim_from_arena(env["Arena"], m)
    return {"InducedBands": (induced_map, m)}


def _exec_induce_from_lf(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    """Genuine direct LF trace computing induced_map[r] = (flip_eval(r), wordAt(r)) without WordIET."""
    lf = env["LF"]
    col = b.col
    n = len(col)
    psi = [0] * n
    for i, target in enumerate(lf):
        psi[target] = i

    ps = split_pieces(env["RawRuns"], b.primary, b.limit)
    mk = mark_from_pieces(ps, b.primary)
    kept_dom: list[int] = []
    for pos, _c, w, keep in ps:
        if keep:
            kept_dom.extend(range(pos, pos + w))
    kept_img = sorted(kept_dom, key=lambda i: (col[i], i))
    dom_rank = {row: r for r, row in enumerate(kept_dom)}
    img_rank = {row: r for r, row in enumerate(kept_img)}
    m = len(kept_dom)

    # Exact first-return correspondence with WordIET (verified 40/40 on fixed_suite):
    # - top[r] corresponds to kept_img[r] (F-order), bot[r] corresponds to kept_dom[r] (L-order)
    # - flip(S).eval(r): first return of psi from kept_dom[r] into kept_img
    # - wordAt(r): reversed labels along lf from kept_img[r] until landing in kept_dom
    induced_map: list[tuple[int, tuple[int, ...]]] = []
    for r in range(m):
        cur = psi[kept_dom[r]]
        steps = 0
        while cur not in img_rank:
            cur = psi[cur]
            steps += 1
            assert steps <= n, "non-terminating psi orbit"
        dst = img_rank[cur]

        cur_w = lf[kept_img[r]]
        w_lf: list[int] = []
        steps = 0
        while cur_w not in dom_rank:
            w_lf.append(col[cur_w])
            cur_w = lf[cur_w]
            steps += 1
            assert steps <= n, "non-terminating lf orbit"
        induced_map.append((dst, tuple(reversed(w_lf))))
    return {"InducedBands": (tuple(induced_map), m), "Mark": mk}


def _exec_materialize(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    return {}


def _exec_drop_zero_gaps_bad(b: BlockInput, env: dict[str, Any]) -> dict[str, Any]:
    """Negative-control lossy op (MUST fail witnessL1 vs witnessL2)."""
    return {"DomGaps": tuple(g for g in env["DomGaps"] if g > 0)}


def build_primitives() -> dict[str, OpSpec]:
    """All bulk, fused, and open-stream primitives with static I/O & FusionState declarations."""
    ops = [
        # --- Unfused whole-array bulk operations (always return Closed) ---
        OpSpec("rle_decode", frozenset({"RawRuns"}), frozenset({"ColL"}), None, FusionState.Closed,
               _exec_rle_decode, "unfused", "Expand runs (c,w) -> L[0..n]"),
        OpSpec("rle_encode", frozenset({"ColL"}), frozenset({"RawRuns"}), None, FusionState.RunStreamWithThinOrder,
               _exec_rle_encode, "unfused", "Scan L[0..n] -> maximal runs (c,w)"),
        OpSpec("split_primary", frozenset({"RawRuns"}), frozenset({"Pieces"}), None, FusionState.Closed,
               _exec_split_primary, "unfused", "Split runs around primary -> materialized Pieces"),
        OpSpec("histogram_all", frozenset({"Pieces"}), frozenset({"ThinHist", "ThickHist", "ThickRowsHist", "Mark"}),
               None, FusionState.Closed, _exec_hist_all, "unfused", "Histogram thin/thick/thick_rows + mark"),
        OpSpec("exclusive_prefix_thin", frozenset({"ThinHist"}), frozenset({"ThinPrefix"}),
               None, FusionState.Closed, _exec_prefix_thin, "unfused", "Exclusive prefix sum over thin[256]"),
        OpSpec("exclusive_prefix_thick", frozenset({"ThickHist"}), frozenset({"ThickPrefix"}),
               None, FusionState.Closed, _exec_prefix_thick, "unfused", "Exclusive prefix sum over thick[256]"),
        OpSpec("exclusive_prefix_all", frozenset({"ThinHist", "ThickRowsHist"}), frozenset({"AllPrefix"}),
               None, FusionState.Closed, _exec_prefix_all, "unfused", "Exclusive prefix sum over thin+thick_rows"),
        OpSpec("filter_thin_runs", frozenset({"Pieces"}), frozenset({"ThinRuns"}),
               None, FusionState.Closed, _exec_filter_thin_runs, "unfused", "Extract ThinRuns from Pieces"),
        OpSpec("filter_strips", frozenset({"Pieces"}), frozenset({"StripsRank"}),
               None, FusionState.Closed, _exec_filter_strips, "unfused", "Extract Strips with thin_before from Pieces"),
        OpSpec("seg_scan_dom_gaps", frozenset({"StripsRank"}), frozenset({"DomGaps"}),
               None, FusionState.Closed, _exec_seg_scan_dom_gaps, "unfused", "Segmented scan strips -> zero-preserving DomGaps"),
        OpSpec("counting_sort_strips_rank", frozenset({"StripsRank", "ThinPrefix", "ThickPrefix"}),
               frozenset({"ImagePairsRank"}), None, FusionState.Closed, _exec_counting_sort_strips_rank,
               "unfused", "Stable counting sort strips by byte using retained ranks"),
        OpSpec("counting_sort_strips_abs", frozenset({"StripsRank", "AllPrefix", "ThickPrefix"}),
               frozenset({"ImageOrderAbs"}), None, FusionState.Closed, _exec_counting_sort_strips_abs,
               "unfused", "Stable counting sort strip indices by byte"),
        OpSpec("scatter_thin_outq", frozenset({"Pieces"}), frozenset({"ThinQueues"}),
               None, FusionState.Closed, _exec_scatter_thin_outq, "unfused", "Isolated pass Pieces -> OutQ16"),
        OpSpec("scatter_thin_flatq", frozenset({"ThinRuns", "ThinPrefix"}), frozenset({"ThinQueues"}),
               None, FusionState.Closed, _exec_scatter_thin_flatq, "unfused", "Isolated pass ThinRuns -> FlatQ16"),
        OpSpec("build_arena_from_dom_img", frozenset({"StripsRank", "DomGaps", "ImagePairsRank", "Mark"}),
               frozenset({"Arena"}), None, FusionState.Closed, _exec_build_arena_from_dom_and_img,
               "unfused", "Assemble Arena from DomGaps + sorted ImagePairsRank"),
        OpSpec("build_arena_classic_3pass", frozenset({"StripsRank", "ThinHist", "ThickRowsHist", "ImageOrderAbs", "AllPrefix", "Mark"}),
               frozenset({"Arena"}), None, FusionState.Closed, _exec_build_arena_classic,
               "unfused", "Classic finish_with + 3-pass Arena build (random gather)"),
        OpSpec("build_lf_counting_sort", frozenset({"ColL"}), frozenset({"LF"}),
               None, FusionState.Closed, _exec_build_lf, "unfused", "Histogram+prefix+scatter full LF[0..n]"),
        OpSpec("induce_from_lf", frozenset({"LF", "RawRuns"}), frozenset({"InducedBands", "Mark"}),
               None, FusionState.Closed, _exec_induce_from_lf, "unfused", "Trace LF[0..n] directly without WordIET"),
        # --- Materialisation barrier (explicitly returns Closed) ---
        OpSpec("materialize", frozenset(), frozenset(), FusionState.RunStream, FusionState.Closed,
               _exec_materialize, "barrier", "Materialisation barrier: closes RunStream and clears thin_order_live"),
        # --- Open-stream combinators (demonstrate the 3-state FusionState lattice!) ---
        OpSpec("stream_open_gap_profile", frozenset({"RawRuns"}),
               frozenset({"StripsRank", "DomGaps", "ThinHist", "ThickHist", "Mark"}),
               FusionState.RunStreamWithThinOrder, FusionState.RunStream,
               _exec_stream_gap_profile, "stream",
               "Open run traversal accumulating gap profile; drops thin symbols -> RunStream"),
        OpSpec("stream_open_gap_profile_keep_thin", frozenset({"RawRuns"}),
               frozenset({"StripsRank", "DomGaps", "ThinHist", "ThickHist", "Mark"}),
               FusionState.RunStreamWithThinOrder, FusionState.RunStreamWithThinOrder,
               _exec_stream_gap_profile, "stream",
               "Open run traversal accumulating gap profile; keeps thin order live -> RunStreamWithThinOrder"),
        OpSpec("stream_open_dom_compact_keep_thin", frozenset({"RawRuns"}),
               frozenset({"DomNodes", "CompactStrips", "ThinHist", "ThickHist", "Mark"}),
               FusionState.RunStreamWithThinOrder, FusionState.RunStreamWithThinOrder,
               _exec_dom_nodes_compact, "stream",
               "Open run traversal emitting DomNodes + 8B CompactStrips; keeps thin order live"),
        OpSpec("stream_open_dom_buckets_keep_thin", frozenset({"RawRuns"}),
               frozenset({"DomNodes", "ByteBuckets", "ThinHist", "Mark"}),
               FusionState.RunStreamWithThinOrder, FusionState.RunStreamWithThinOrder,
               _exec_dom_nodes_buckets, "stream",
               "Open run traversal emitting DomNodes + per-byte FIFO strip buckets; keeps thin order live"),
        OpSpec("stream_attach_outq", frozenset({"RawRuns"}), frozenset({"ThinQueues"}),
               FusionState.RunStreamWithThinOrder, FusionState.Closed,
               _exec_stream_attach_outq, "stream",
               "Emit OutQ16 thin queues inside the open run traversal -> Closed"),
        OpSpec("stream_attach_thin_runs", frozenset({"RawRuns"}), frozenset({"ThinRuns"}),
               FusionState.RunStreamWithThinOrder, FusionState.Closed,
               _exec_stream_attach_thin_runs, "stream",
               "Emit unexpanded ThinRuns inside the open run traversal -> Closed"),
        # --- Explicit fused primitives (priced from measured kernels, NO % discounts!) ---
        OpSpec("fused_pass1_shipped", frozenset({"RawRuns"}),
               frozenset({"StripsRank", "ThinHist", "ThickHist", "ThickRowsHist", "Mark", "ThinQueues"}),
               FusionState.RunStreamWithThinOrder, FusionState.Closed,
               _exec_pass1_shipped, "fused",
               "Shipped Pass 1 construct_first_slot8 (AVX2 OutQ16 + strips_raw[3*ns])"),
        OpSpec("fused_hist_prefix_all", frozenset({"ThinHist", "ThickRowsHist", "ThickHist"}),
               frozenset({"AllPrefix", "ThickPrefix"}),
               None, FusionState.Closed,
               lambda b, e: {**_exec_prefix_all(b, e), **_exec_prefix_thick(b, e)},
               "fused", "Fused histogram prefix sums (all + thick)"),
        OpSpec("fused_hist_prefix_rank", frozenset({"ThinHist", "ThickHist"}),
               frozenset({"ThinPrefix", "ThickPrefix"}),
               None, FusionState.Closed,
               lambda b, e: {**_exec_prefix_thin(b, e), **_exec_prefix_thick(b, e)},
               "fused", "Fused histogram prefix sums (thin + thick)"),
        OpSpec("fused_rank_nodes_from_edges", frozenset({"StripsRank", "ThinHist", "ThickHist", "Mark"}),
               frozenset({"Arena"}),
               None, FusionState.Closed, _exec_build_arena_rank,
               "fused", "#3812 rank_nodes_from_edges (single-pass retained-coordinate arena build)"),
        OpSpec("fused_close_arena_compact", frozenset({"DomNodes", "CompactStrips", "ThinHist", "ThickHist", "Mark"}),
               frozenset({"Arena"}),
               None, FusionState.Closed, _exec_close_arena_compact,
               "fused", "Close arena from pre-emitted DomNodes + 8B CompactStrips (no domain pass)"),
        OpSpec("fused_close_arena_buckets", frozenset({"DomNodes", "ByteBuckets", "ThinHist", "Mark"}),
               frozenset({"Arena"}),
               None, FusionState.Closed, _exec_close_arena_buckets,
               "fused", "Close arena from pre-emitted DomNodes + per-byte FIFO buckets (no image scatter!)"),
        OpSpec("fused_run_traverse_gap_and_outq", frozenset({"RawRuns"}),
               frozenset({"StripsRank", "DomGaps", "ThinHist", "ThickHist", "Mark", "ThinQueues"}),
               FusionState.RunStreamWithThinOrder, FusionState.Closed,
               _exec_fused_gap_and_outq, "fused",
               "Single run traversal emitting GapProfile + Strips + OutQ16"),
        OpSpec("fused_run_traverse_dom_compact_and_outq", frozenset({"RawRuns"}),
               frozenset({"DomNodes", "CompactStrips", "ThinHist", "ThickHist", "Mark", "ThinQueues"}),
               FusionState.RunStreamWithThinOrder, FusionState.Closed,
               _exec_fused_dom_compact_and_outq, "fused",
               "Single AVX2 run traversal emitting DomNodes + 8B CompactStrips + OutQ16"),
        OpSpec("fused_run_traverse_dom_buckets_and_outq", frozenset({"RawRuns"}),
               frozenset({"DomNodes", "ByteBuckets", "ThinHist", "Mark", "ThinQueues"}),
               FusionState.RunStreamWithThinOrder, FusionState.Closed,
               _exec_fused_dom_buckets_and_outq, "fused",
               "Single AVX2 run traversal emitting DomNodes + per-byte FIFO strip buckets + OutQ16"),
        # --- Elimination & seal (post-arena; shared consumer boundary) ---
        OpSpec("elim_and_seal", frozenset({"Arena", "Mark"}), frozenset({"InducedBands"}),
               None, FusionState.Closed, _exec_elim_and_seal,
               "fused", "WordIET right-end elimination + band sealing (worker stack)"),
        OpSpec("elim_and_fused_seal_wire", frozenset({"Arena", "Mark", "ThinQueues"}), frozenset({"InducedBands"}),
               None, FusionState.Closed, _exec_elim_and_seal,
               "fused", "atlas-stack D1+D9+D5: BM8+V6c elimination + fused seal-and-wire"),
    ]
    return {op.name: op for op in ops}


NEGATIVE_CONTROL_DROP_ZERO = OpSpec(
    "drop_zero_gaps", frozenset({"DomGaps"}), frozenset({"DomGaps"}),
    None, FusionState.Closed, _exec_drop_zero_gaps_bad,
    "negative_control", "Negative control: drops zero-width domain gaps (MUST FAIL witnessL1 vs witnessL2)",
)


def execute_program(prog: tuple[str, ...], block: BlockInput, ops: dict[str, OpSpec] | None = None) -> tuple[dict[str, Any], FusionState]:
    if ops is None:
        ops = build_primitives()
    env: dict[str, Any] = {"RawRuns": block.runs}
    fstate = FusionState.RunStreamWithThinOrder
    for name in prog:
        op = ops[name]
        if op.min_in_state is not None and fstate < op.min_in_state:
            raise ValueError(f"Op {name} requires FusionState >= {op.min_in_state.name}, got {fstate.name}")
        missing = op.requires - set(env.keys())
        if missing:
            raise ValueError(f"Op {name} missing inputs {sorted(missing)} (have {sorted(env.keys())})")
        env.update(op.exec_fn(block, env))
        if op.out_state is not None:
            fstate = op.out_state
    return env, fstate


# Reference pipelines expressed directly in the DSL
REF_CLASSIC: tuple[str, ...] = (
    "fused_pass1_shipped",
    "fused_hist_prefix_all",
    "counting_sort_strips_abs",
    "build_arena_classic_3pass",
    "elim_and_seal",
)

REF_RETAINED_RANKS_3812: tuple[str, ...] = (
    "fused_pass1_shipped",
    "fused_rank_nodes_from_edges",
    "elim_and_seal",
)

REF_ATLAS_STACK_CLASSIC: tuple[str, ...] = (
    "fused_pass1_shipped",
    "fused_hist_prefix_all",
    "counting_sort_strips_abs",
    "build_arena_classic_3pass",
    "elim_and_fused_seal_wire",
)

REF_ATLAS_STACK_RETAINED: tuple[str, ...] = (
    "fused_pass1_shipped",
    "fused_rank_nodes_from_edges",
    "elim_and_fused_seal_wire",
)

# Pre-elimination targets (Pass 1 -> Arena + ThinQueues + Mark)
TARGET_PRE_ELIM = frozenset({"Arena", "ThinQueues", "Mark"})
# Full targets (Pass 1 -> InducedBands + ThinQueues + Mark)
TARGET_FULL = frozenset({"InducedBands", "ThinQueues", "Mark"})
