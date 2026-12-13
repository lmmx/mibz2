"""Generate the `out-scratch-flat` src port from #3200's measured overlay, by exact line ranges.

The code is the code the i9 measured (`bench-pshl-flat-tour-i9`, arm OSF), with three kinds of
removal only: the other research modes (reference flat, ranked inline, the other walks), the
telemetry counters and diagnostics, and the runtime mode switch. Run from the repository root;
writes src/open/out_tail_tour.rs and src/open/endpoint/out_scratch_flat.rs.
"""

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SRC = ROOT / "research/composition-probes/out-tail-packed-tour-inline-flat"


def lines(name, a, b):
    """Lines a..b (1-based, inclusive) of the overlay file `name`."""
    return (SRC / name).read_text().splitlines()[a - 1 : b]


def strip_telemetry(body):
    """Drop `#[cfg(diag)]` statements (one line, or a braced block) and the counters."""
    res, i = [], 0
    while i < len(body):
        s = body[i].strip()
        if s == "#[cfg(diag)]":
            i += 1
            if body[i].strip().endswith("{"):
                d = body[i].count("{") - body[i].count("}")
                while d > 0:
                    i += 1
                    d += body[i].count("{") - body[i].count("}")
            i += 1
            continue
        if re.search(r"\b(TOURS|VISITS|PEAK_\w+|SUM_\w+)\.fetch_", s) or s.startswith(
            "let meta_cap = self.next_page.capacity()"
        ):
            i += 1
            continue
        res.append(body[i])
        i += 1
    return res


REPAIRS = [
    # Exactness repair (PR #3237's review): phase 2 ends as the stock walk (`emit`) ends, never
    # with `false` once the evacuation may have overwritten `edges`. The cycle through the
    # marked row may spell fewer than `n` bytes (other LF cycles made only of thick rows): the
    # block is then that cycle repeated (`repeat`); a word past `n` is clamped, as `emit` does.
    (
        """                        if end > n {
                            return false;
                        }
""",
        """                        if end > n {
                            // a word past `n`: clamped, as the stock walk does
                            out[d..n].copy_from_slice(&value[..n - d]);
                            return finish(n, n, out);
                        }
""",
    ),
    (
        """        if d != n {
            return false;
        }
        out.truncate(d);
        true
    }
""",
        """        finish(d, n, out)
    }
""",
    ),
    (
        """            if d + value.len() + extra > n {
                return false;
            }
""",
        """            if d + value.len() + extra > n {
                // a word past `n`: clamped, as the stock walk does
                out[d..n].copy_from_slice(&value[..n - d]);
                return finish(n, n, out);
            }
""",
    ),
    (
        """            if d >= n {
                return false;
            }
""",
        "",
    ),
    (
        """    for &word in evac {
        let w = word as usize;
""",
        """    for &word in evac {
        // stop as soon as `n` is reached, before any word, as the stock walk does after each
        if d >= n {
            break;
        }
        let w = word as usize;
""",
    ),
    (
        """    if d != n {
        return false;
    }
    out.truncate(d);
    true
}
""",
        """    finish(d, n, out)
}

/// The end of phase 2, exactly as the stock walk ends (`emit`): the cycle through the marked
/// row spelled `d` bytes; the block is its first `n`, repeated to `n` when it is shorter
/// (`repeat`). Always `true`: past the evacuation `edges` is not the stock walk's any more
#[inline]
fn finish(d: usize, n: usize, out: &mut Vec<u8>) -> bool {
    out.truncate(d.min(n));
    super::repeat(n, out);
    true
}
""",
    ),
]


def repair_phase2(text):
    """Apply the named exactness repairs, each exactly once."""
    for old, new in REPAIRS:
        assert text.count(old) == 1, old
        text = text.replace(old, new)
    return text


TOUR_HEAD = """//! The out-tail paged tour (research feature `out-scratch-flat`; investigation
//! `decoder-composition--osf-production-port`, from `OutTailU16_V2` in
//! `research/composition-probes/out-tail-packed-tour-inline-flat`, #3200).
//!
//! Open's walk from 96 evenly spaced anchors, each followed eight lanes at a time in quanta of
//! 32 steps, with every step's code written as a `u16` into fixed 512-byte pages carved from the
//! top of the block's own output buffer (which is not yet written), linked by a `u16` page list.
//! The 96 segments are then joined in the order their absorbing sentinels name and spelled
//! from the bottom of the same buffer upwards. A page is spelled only while the spelling cannot
//! reach the lowest unread page (the hoisted check `d + cnt * INLINE <= safe_top`); past that
//! point the codes not yet spelled are moved into `edges`, which is dead once the tour has read
//! it, and spelled from there. The only memory kept across blocks is the page list.
//!
//! **Exactness.** The tour returns `false`, leaving `out` to be rewritten by the stock walk,
//! only in phase 1: when its preconditions fail (block size, code count or width, page budget)
//! or the anchors do not form one cycle covering every retained row exactly once. Phase 2 never
//! returns `false` (its evacuation may already have overwritten `edges`): it ends exactly as the
//! stock walk (`emit`) ends. The cycle through the marked row can spell fewer than `n` bytes,
//! when other LF cycles consist only of thick rows; the block is then that cycle repeated to `n`
//! (`repeat`), as libbzip2 decodes it; a word that would pass `n` is clamped. (#3200's overlay,
//! measured on the i9, returned `false` there and walked a clobbered `edges`; PR #3237's review
//! found it, and `spirals::off_cycle_thick_strip_is_exact` keeps it found.)
//!
//! Safe Rust only.

use super::{long_word, INLINE, LONG};

const N: usize = 96;
const LANES: usize = 8;
const QUANTUM: usize = 32;
/// Exactly eight quanta, so a quantum never straddles a page
const PAGE_CODES: usize = 256;
const U16_PAGE_BYTES: usize = PAGE_CODES * 2;
const NONE_PAGE: u16 = u16::MAX;

/// The tour's only retained state: the page list
#[derive(Default)]
pub(super) struct Arena {
    next_page: Vec<u16>,
}
"""


def tour():
    """The out-tail tour module: the v2 walk, its helpers, and nothing else."""
    helpers = lines("out_tail_tour.rs", 273, 321)
    # drop pack12/unpack12 and anything after read_u16_page256
    try_walk = """
impl Arena {
    /// Walk the block through the out-tail tour into `out`; `false` if it does not apply (the
    /// caller then walks it the stock way, rewriting `out`)
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_walk(
        &mut self,
        links: &mut [u32],
        eligible: bool,
        root: u32,
        bits: u32,
        slots: &[[u8; INLINE]],
        widths: &[u8],
        long: &[u8],
        size: usize,
        out: &mut Vec<u8>,
    ) -> bool {
        eligible && self.try_walk_out_u16_v2::<false>(links, root, bits, slots, widths, long, size, out)
    }
"""
    v2 = lines("out_tail_tour.rs", 1708, 2094)
    tail = lines("out_tail_tour.rs", 2340, 2394)
    body = helpers + try_walk.splitlines() + v2 + ["}"] + [""] + tail
    body = strip_telemetry(body)
    text = TOUR_HEAD + "\n" + "\n".join(body) + "\n"
    text = repair_phase2(text)
    hot = "            for step in 0..QUANTUM {\n"
    assert text.count(hot) == 1
    text = text.replace(
        hot,
        "            // the measured loop: one quantum's step across the eight lanes, kept as measured\n"
        "            #[allow(clippy::needless_range_loop)]\n" + hot,
    )
    return text


FLAT_HEAD = """//! Out-scratch flat spelling (research feature `out-scratch-flat`; investigation
//! `decoder-composition--osf-production-port`, from `OutScratchFlat` in
//! `research/composition-probes/out-tail-packed-tour-inline-flat`, #3200).
//!
//! The elimination of [`super::Kernel::induced`] on the same node arena in `edges`, except that
//! a step spells its word at once onto a flat tape, and the tape is the dead tail of the block's
//! own output buffer (past the queues `outq` filled), so it costs no allocation and no memset.
//! The bands are then read off the nodes: a word shorter than `INLINE` is sealed inline, a long
//! word is copied into `spelling` in the stock `long_slot` format, sharing an earlier copy when
//! a 1,024-entry table in dead `edges` finds the same bytes (long words only).
//!
//! **The fallback is exact and inside Open.** When the tail is too small to hold a tape, or a
//! block's words overflow it, the construction returns `None` before it writes any band, code or
//! spelling, and the caller builds the block with `induced_inline_short`: the stock elimination
//! and rules, short words inline without hashing, long words deduplicated the same way. Either
//! construction yields the same block bytes; the dictionaries may number codes differently.
//!
//! Safe Rust only.

#![allow(clippy::too_many_arguments)]

// The overlay this is ported from was appended to the end of `endpoint.rs`; importing the
// endpoint's scope keeps every name it used resolving to the same item
use super::*;
"""


def flat():
    """The out-scratch flat module: its arena, construction and inline-short fallback."""
    arena = lines("flat_arena.rs", 7, 16) + lines("flat_arena.rs", 117, 205)
    reset_hash = lines("inline_flat.rs", 209, 236)
    kernel = ["impl Kernel {"] + lines("inline_flat.rs", 456, 889)
    elim = lines("inline_flat.rs", 891, 1078)
    body = arena + [""] + reset_hash + [""] + kernel + [""] + elim
    text = "\n".join(body) + "\n"
    # RANK is false in OSF: remove the ranked variants
    for block in (
        "\n        if RANK {\n            // `e` is dropped here; all of `edges` is dead scratch before wire()!\n"
        "            rank_hot_codes(bands, inline16, lens, edges);\n        }\n",
        "\n        if RANK {\n            rank_hot_codes(bands, inline16, lens, edges);\n        }\n",
    ):
        assert text.count(block) == 1, block
        text = text.replace(block, "\n")
    text = text.replace("super::long_word(", "super::super::long_word(").replace(
        "super::long_slot(", "super::super::long_slot("
    )
    text = text.replace(", const RANK: bool>", ">").replace("<const RANK: bool>", "")
    text = text.replace("::<Wide, RANK>", "::<Wide>").replace("::<Narrow, RANK>", "::<Narrow>")
    text = text.replace("induced_inline_short::<RANK>", "induced_inline_short")
    text = re.sub(r"\n\s*super::out_tail_tour::record_flat_overflow\(\);", "", text)
    text = text.replace(
        "pub(super) fn induced_out_scratch_flat", "pub(in crate::open) fn induced_out_scratch_flat"
    )
    text = text.replace("pub(super) const FLAT_SPACE", "const FLAT_SPACE").replace(
        "pub(super) fn flat_atom", "fn flat_atom"
    )
    text = text.replace("pub(super) struct FlatSlice", "struct FlatSlice").replace(
        "pub(super) fn create", "fn create"
    )
    text = re.sub(r"pub\(super\) (fn (get|put|bytes|short_array))", r"\1", text)
    text = text.replace("pub(super) stop", "stop").replace("pub(super) failed", "failed")
    return FLAT_HEAD + "\n" + text


if __name__ == "__main__":
    (ROOT / "src/open/out_tail_tour.rs").write_text(tour())
    (ROOT / "src/open/endpoint/out_scratch_flat.rs").write_text(flat())
    import subprocess

    subprocess.run(
        [
            "rustfmt",
            "--edition",
            "2021",
            "src/open/out_tail_tour.rs",
            "src/open/endpoint/out_scratch_flat.rs",
        ],
        cwd=ROOT,
        check=True,
    )
    print("wrote src/open/out_tail_tour.rs and src/open/endpoint/out_scratch_flat.rs")
