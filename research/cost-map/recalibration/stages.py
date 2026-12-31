"""Which stage a line of the decoder belongs to.

An address of the release's build has a chain of inlined functions, innermost first
(`addr2line -i`). The first of them that is the decoder's own source and that a rule takes gives the
stage. The rules name files and functions, never lines, so most releases need no change; a file that
no rule takes is `unmapped`, and a run or a ledger with more than `UNMAPPED_LIMIT` of its cost there
is refused until the rule is written.

Stages follow `stage-counters-i9` (0.5.33) where the decoder still has them apart. Two are newer:

- `rank_front`: move-to-front, zero runs and Open's first pass in one step (`front-ranks`, 0.5.39);
- `joined_front`: the Huffman lookups and `rank_front` in one loop (`joined`, 0.5.41).
"""

from __future__ import annotations

import re
from pathlib import Path

UNMAPPED_LIMIT = 0.01

STAGES = (
    "magic_scan",
    "huffman_scan",
    "joined_front",
    "mtf_rle2",
    "rank_front",
    "pass1",
    "induction",
    "wiring",
    "chase_or_walk",
    "fallback_bwt",
    "spelling",
    "rle1",
    "crc",
    "other_overhead",
    "libc",
)
# Not the decoder's: reported apart, never priced
OUTSIDE = ("driver", "unmapped")

# Shared by several stages: the caller's rule decides
HELPERS = {("open.rs", "long_word")}

# (file under src/, function, stage), the first that matches; a pattern is matched whole
RULES = [
    (r"joined/fused\.(rs|s)", r".*", "joined_front"),
    (r"joined/dense\.rs", r".*", "rank_front"),
    (r"joined/front\.rs", r"(front|dense_way|made|has_made|slots|spent).*", "rank_front"),
    (r"joined/(lanes\.(rs|s)|fast\.rs|quick\.rs|tree\.rs|layout\.rs|head\.rs|front\.rs)", r".*", "huffman_scan"),
    (r"joined\.rs", r".*", "huffman_scan"),
    (r"(huff|bits|block)\.rs", r".*", "huffman_scan"),
    (r"stream\.rs", r".*", "huffman_scan"),
    (r"magic_avx2\.rs", r".*", "magic_scan"),
    (r"pooled\.rs", r"(find_blocks|bitset|hit|patterns|block_magics|read48).*", "magic_scan"),
    (r"(placed/contiguous|pooled/par_fused|pooled)\.rs", r"candidates.*", "magic_scan"),
    (r"runs/ranks\.rs", r".*", "rank_front"),
    (r"(mtf|runs)\.rs", r".*", "mtf_rle2"),
    (r"runs/(split16|fold)\.rs", r".*", "mtf_rle2"),
    (r"crc\.rs", r".*", "crc"),
    (r"rle\.rs", r".*", "rle1"),
    (r"open/interval_rle\.rs", r".*", "rle1"),
    (r"placed/contiguous\.rs", r"(finish|linear_finish).*", "rle1"),
    (r"(bwt|cells)(\.rs|/.*)", r".*", "fallback_bwt"),
    (r"lib\.rs", r"(column|invert_queued|decode_inverted).*", "fallback_bwt"),
    (r"open\.rs", r"(wire_|grow_edges|links).*", "wiring"),
    (r"open\.rs", r"(induced_).*", "induction"),
    (r"open\.rs", r"(walk).*", "chase_or_walk"),
    (r"open\.rs", r"(emit|piece|take_piece|dst).*", "spelling"),
    (r"open\.rs", r"(run|run_|try_|invert|route_|sym_open|takes_|open_capped|open_opened|new|default|wants_|reads_|cells_).*", "other_overhead"),
    (r"open\.rs", r".*", "pass1"),
    (r"open/outq\.rs", r"(wire|fill_fwd|cell_xor|cursor|write_).*", "wiring"),
    (r"open/flatq\.rs", r"(wire|fill_fwd).*", "wiring"),
    (r"open/(outq|flatq)\.rs", r".*", "pass1"),
    (r"open/endpoint(\.rs|/.*)", r"(build_edges|project_gaps|rank_nodes_from_edges)", "wiring"),
    (r"open/endpoint(\.rs|/.*)", r".*", "induction"),
    (r"open/out_tail_tour\.rs", r"(settle).*", "rle1"),
    (r"open/out_tail_tour\.rs", r"(spell|copy_long|evacuate|finish|edges_as_bytes).*", "spelling"),
    (r"open/out_tail_tour\.rs", r".*", "chase_or_walk"),
    (r"open/out_tail_tour/program\.rs", r"(emit|spell|finish|follow).*", "spelling"),
    (r"open/out_tail_tour/program\.rs", r"(edit).*", "rle1"),
    (r"open/out_tail_tour/program\.rs", r".*", "chase_or_walk"),
    (r"open/lanes\.rs", r".*", "chase_or_walk"),
    (r"(placed|pooled|parallel|coop|whole)(\.rs|/.*)", r".*", "other_overhead"),
    (r"(lib|read|demand_zero|trace|kernel_hits)\.rs", r".*", "other_overhead"),
]
_COMPILED = [(re.compile(f), re.compile(g), s) for f, g, s in RULES]


def function(name: str) -> str:
    """`mibz2::open::Kernel::wire_fwd_edges::<true>` or its mangled tail, as `wire_fwd_edges`."""
    name = re.sub(r"::h[0-9a-f]{16}$", "", name)
    while re.search(r"<[^<>]*>", name):  # generics, and `<T as Trait>::f`
        name = re.sub(r"<[^<>]*>", "", name)
    parts = [p for p in name.split("::") if p and p != "{{closure}}" and not p.startswith("{closure")]
    return parts[-1] if parts else name


def assembly(symbol: str, root: str) -> tuple[str, str] | None:
    """(function, file) of a mangled symbol, for code that carries no lines of the decoder's, as its assembly.

    `_RNvNtNtCs35JPChbaZYn_5mibz26joined5fused4HERE_turns` is `joined/fused.rs`'s `HERE_turns`."""
    crate = re.match(r"_R\w*?Cs[0-9A-Za-z]+_(?=\d)", symbol)  # the first crate named, not a generic's
    if crate is None or not symbol.startswith("5mibz2", crate.end()):
        return None
    parts, k = [], crate.end()
    while m := re.match(r"(\d+)_?", symbol[k:]):
        k += m.end()
        parts.append(symbol[k : k + int(m.group(1))])
        k += int(m.group(1))
    parts = parts[1:]
    for n in range(len(parts), 0, -1):
        file = Path(root) / "src" / ("/".join(parts[:n]) + ".rs")
        if file.is_file():
            return "".join(parts[n:]) + symbol[k:] or parts[-1], str(file)
    return None


def source(path: str, root: str) -> str | None:
    """The file under the release's `src/`, or None where the line is not the decoder's."""
    path = path.replace("/./", "/")
    prefix = root.rstrip("/") + "/src/"
    if path.startswith(prefix):
        return path[len(prefix) :]
    return path[4:] if path.startswith("src/") else None


def inner_files(frames: list[tuple[str, str]], root: str) -> tuple[str, ...]:
    """The decoder's files in an address's frames, from the innermost to the one that `stage` names."""
    named = stage(frames, root)[1:]
    out = []
    for name, path in frames:
        if (file := source(path, root)) is not None:
            out.append(file)
            if (file, function(name)) == named:
                break
    return tuple(dict.fromkeys(out))


def stage(frames: list[tuple[str, str]], root: str) -> tuple[str, str | None, str]:
    """(stage, file, function) of an address from its inlined frames, innermost first."""
    first = None
    for name, path in frames:
        file = source(path, root)
        if file is None:
            continue
        fn = function(name)
        first = first or (file, fn)
        if (file, fn) in HELPERS:
            continue
        for f, g, s in _COMPILED:
            if f.fullmatch(file) and g.fullmatch(fn):
                return s, file, fn
    if first is not None:
        return "unmapped", first[0], first[1]
    name, path = frames[-1] if frames else ("?", "?")
    if "/examples/" in path or path.startswith("examples/"):
        return "driver", None, function(name)
    return "other_overhead" if "/rustc/" in path or "/library/" in path else "unmapped", None, function(name)
