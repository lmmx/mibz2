"""Build, unit-test, verify, and screen all Open 4-lane shared-action arms in private overlays.

Zero modifications are ever made to the repository checkout's `src/`.
"""

import os
import random
import shutil
import statistics
import subprocess
import sys
from pathlib import Path

P = Path(__file__).resolve().parent
ROOT = P.parents[2]
BASE = ROOT / "target" / "open-shared-actions" / "arms"
FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Cembed-bitcode=yes",
    "-Cdebuginfo=line-tables-only",
]


def swap(src: Path, rel: str, old: str, new: str) -> None:
    path = src / rel
    text = path.read_text()
    c = text.count(old)
    if c != 1:
        raise ValueError(f"{rel}: expected 1 occurrence, got {c} for:\n{old}")
    path.write_text(text.replace(old, new, 1))


def patch_l2(src: Path) -> None:
    """Law 2: Descriptor-attached terminal byte (spelling[start..end], Lit(c)) + LONG copy/hash elision."""
    swap(
        src,
        "open.rs",
        "const LONG: u8 = u8::MAX;",
        """const LONG: u8 = u8::MAX;
const LONG_TERM: u8 = u8::MAX - 1;

#[inline(always)]
fn long_slot_term(start: u32, end: u32, term: u8) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot[8] = term;
    slot
}""",
    )
    # Endpoint: attach terminal byte to descriptor; reuse already-memoized LONG rules in O(1); skip contents hash on LONG_TERM
    swap(
        src,
        "open/endpoint.rs",
        """        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (super::long_slot(start, spelling.len() as u32), LONG)
        }""",
        """        } else {
            let r = self.rule(id);
            let tag = self.a[r + 3];
            let (start, end) = if tag != u32::MAX {
                let s = tag & 0x7fff_ffff;
                (s, s + self.a[r + 2])
            } else {
                let s = spelling.len() as u32;
                self.append(id, stack, spelling);
                (s, spelling.len() as u32)
            };
            (super::long_slot_term(start, end, byte), super::LONG_TERM)
        }""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }""",
        """        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if len == super::LONG_TERM {
            let code = self.insert(entry, len);
            if !self.pairs.is_empty() {
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
            }
            return code;
        }
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }""",
    )
    # Emit fallback
    swap(
        src,
        "open.rs",
        """        if len != LONG {
            // `at < n` here, so the copy ends within `n + 16`
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
        """        if len < LONG_TERM {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if len == LONG_TERM && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    # emit_bidirectional fallback (front + back)
    swap(
        src,
        "open.rs",
        """        if lf != LONG && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else {
            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        """        if lf < LONG_TERM && hi - lo >= INLINE {
            out[lo..lo + INLINE].copy_from_slice(&inline[cf]);
            lo += usize::from(lf);
        } else if lf >= LONG_TERM {
            let word = long_word(&inline[cf], spelling);
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if lf == LONG_TERM && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }
        } else {
            let word = &inline[cf][..usize::from(lf)];
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
    )
    swap(
        src,
        "open.rs",
        """        if lb != LONG && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else {
            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }""",
        """        if lb < LONG_TERM && hi - lo >= INLINE {
            let shifted = u128::from_le_bytes(inline[cb]) << (8 * (INLINE - usize::from(lb)));
            out[hi - INLINE..hi].copy_from_slice(&shifted.to_le_bytes());
            hi -= usize::from(lb);
        } else if lb >= LONG_TERM {
            if lb == LONG_TERM && lo < hi {
                hi -= 1;
                out[hi] = inline[cb][8];
            }
            let word = long_word(&inline[cb], spelling);
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        } else {
            let word = &inline[cb][..usize::from(lb)];
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }""",
    )
    # lanes.rs: handle LONG_TERM cleanly
    swap(
        src,
        "open/lanes.rs",
        "use super::{emit, long_word, repeat, INLINE, LONG};",
        "use super::{emit, long_word, repeat, INLINE, LONG, LONG_TERM};",
    )
    swap(
        src,
        "open/lanes.rs",
        """        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }""",
        """        if len < LONG_TERM && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let mut word = if len == LONG {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }""",
        """    fn spill_word(&mut self, lane: &mut Lane, code: usize, len: u8) {
        let mut word = if len >= LONG_TERM {
            long_word(&self.inline[code], self.spelling)
        } else {
            &self.inline[code][..usize::from(len)]
        };
        loop {
            let o = usize::from(lane.off);
            let take = word.len().min(SLAB.saturating_sub(o));
            lane.slab[o..o + take].copy_from_slice(&word[..take]);
            let next_o = o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                break;
            }
        }
        if len == LONG_TERM {
            let o = usize::from(lane.off);
            lane.slab[o] = self.inline[code][8];
            let next_o = o + 1;
            lane.off = next_o as u16;
            if next_o == SLAB {
                self.flush_full_chunk(lane);
            }
        }
    }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {""",
        """                if len < LONG_TERM && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG_TERM {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen + 1 <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        lanes[i].slab[o + wlen] = inline[code][8];
                        off[i] = o + wlen + 1;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {""",
    )
    # Fix unit tests that check long_word directly on LONG_TERM
    swap(
        src,
        "open/checks.rs",
        """        } else if k.lens[c as usize] != LONG {
            assert_eq!(w, k.inline16[c as usize][..usize::from(k.lens[c as usize])]);
        } else {
            assert_eq!(w, long_word(&k.inline16[c as usize], &k.spelling));
        }""",
        """        } else if k.lens[c as usize] < super::LONG_TERM {
            assert_eq!(w, k.inline16[c as usize][..usize::from(k.lens[c as usize])]);
        } else if k.lens[c as usize] == super::LONG_TERM {
            let mut full = long_word(&k.inline16[c as usize], &k.spelling).to_vec();
            full.push(k.inline16[c as usize][8]);
            assert_eq!(w, full.as_slice());
        } else {
            assert_eq!(w, long_word(&k.inline16[c as usize], &k.spelling));
        }""",
    )
    swap(
        src,
        "open/spirals.rs",
        """        if len == LONG {
            words.extend_from_slice(long_word(&k.inline16[256 + i], &k.spelling));
        } else {""",
        """        if len == super::LONG_TERM {
            words.extend_from_slice(long_word(&k.inline16[256 + i], &k.spelling));
            words.push(k.inline16[256 + i][8]);
        } else if len == LONG {
            words.extend_from_slice(long_word(&k.inline16[256 + i], &k.spelling));
        } else {""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        assert_eq!(
            super::super::long_word(&dict.inline16[c1], dict.spelling),
            [&[7; 16][..], &[9]].concat()
        );""",
        """        let mut got = super::super::long_word(&dict.inline16[c1], dict.spelling).to_vec();
        if dict.lens[c1] == super::super::LONG_TERM {
            got.push(dict.inline16[c1][8]);
        }
        assert_eq!(got, [&[7; 16][..], &[9]].concat());""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """            } else {
                assert_eq!(len, LONG);
                assert_eq!(spelling[start..], want);
            }""",
        """            } else {
                assert!(len == LONG || len == super::super::LONG_TERM);
                let mut got = spelling[start..].to_vec();
                if len == super::super::LONG_TERM {
                    got.push(inline[8]);
                }
                assert_eq!(got, want);
            }""",
    )


def patch_l6(src: Path) -> None:
    """Law 6: Selective LONG>=16B chunk-safe output-buffer first_pos memoization, keeping u128 <16B inline."""
    swap(
        src,
        "open.rs",
        "const LONG: u8 = u8::MAX;",
        """const LONG: u8 = u8::MAX;
const LONG_LAZY: u8 = u8::MAX - 2;

#[inline(always)]
fn long_slot_lazy(rule_id: u32, rlen: u32, term: u8) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&rule_id.to_le_bytes());
    slot[4..8].copy_from_slice(&rlen.to_le_bytes());
    slot[8] = term;
    slot
}

/// Expand a lazy LONG rule into `dst` (used by `emit` / `emit_bidirectional` / tests).
fn expand_lazy_rule(rules: &mut [u32], stack: &mut Vec<u32>, root_id: u32, out: &mut Vec<u8>, limit: usize) {
    stack.clear();
    stack.push(root_id);
    while let Some(id) = stack.pop() {
        if out.len() >= limit {
            break;
        }
        if id <= 256 {
            out.push((id - 1) as u8);
        } else {
            let r = (id - 257) as usize * 4;
            let tag = rules[r + 3];
            if tag >> 28 == 0 {
                let bytes = (u128::from(rules[r])
                    | (u128::from(rules[r + 1]) << 32)
                    | (u128::from(rules[r + 2]) << 64)
                    | (u128::from(tag & 0x00ff_ffff) << 96))
                    .to_le_bytes();
                let slen = ((tag >> 24) as usize).min(limit - out.len());
                out.extend_from_slice(&bytes[..slen]);
            } else if tag != u32::MAX {
                let p = (tag & 0x7fff_ffff) as usize;
                let rlen = (rules[r + 2] as usize).min(limit - out.len());
                out.extend_from_within(p..p + rlen);
            } else {
                stack.push(rules[r + 1]);
                stack.push(rules[r]);
            }
        }
    }
}""",
    )
    swap(
        src,
        "open.rs",
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    lazy_rules: Vec<u32>,\n    lazy_stack: Vec<u32>,",
    )
    # Don't reserve 48 KiB spelling when INDUCE in L6
    swap(
        src,
        "open.rs",
        """        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        """        self.lazy_rules.clear();""",
    )
    # Endpoint: retain e.a[base..top] into lazy_rules; skip append() and contents hash for LONG
    swap(
        src,
        "open/endpoint.rs",
        """            inline16,
            lens,
            ..
        } = self;""",
        """            inline16,
            lens,
            lazy_rules,
            ..
        } = self;""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        e.assign_bottom(stats.retained as u32);""",
        """        e.assign_bottom(stats.retained as u32);
        lazy_rules.clear();
        lazy_rules.extend_from_slice(&e.a[e.base..e.top]);""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (super::long_slot(start, spelling.len() as u32), LONG)
        }""",
        """        } else {
            let rlen = self.a[self.rule(id) + 2];
            (super::long_slot_lazy(id, rlen, byte), super::LONG_LAZY)
        }""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }""",
        """        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if len == super::LONG_LAZY {
            let code = self.insert(entry, len);
            if !self.pairs.is_empty() {
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
            }
            return code;
        }
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }""",
    )
    # Pass lazy_rules & lazy_stack into lanes::walk and emit/emit_bidirectional
    swap(
        src,
        "open.rs",
        """        if use_lanes {
            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            walk_slices(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }""",
        """        if use_lanes {
            lanes::walk_lazy(
                &mut self.edges[..m],
                &self.spelling,
                &mut self.lazy_rules,
                &mut self.lazy_stack,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            emit_lazy(
                self.predecessor,
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &mut self.lazy_rules,
                &mut self.lazy_stack,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                out,
            );
        }""",
    )
    # Add emit_lazy right after emit_bidirectional in open.rs
    swap(
        src,
        "open.rs",
        """/// The walk over the retained rows from the marked one, each row's word appended;""",
        """#[allow(clippy::too_many_arguments)]
fn emit_lazy(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    lazy_rules: &mut [u32],
    lazy_stack: &mut Vec<u32>,
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if !lens.iter().any(|&l| l == LONG_LAZY) {
        walk_slices(predecessor, edges, extra, spelling, inline16, lens, n, mark, bits, out);
        return;
    }
    // Single-cursor fallback with post-order first_pos memoization directly in `out`.
    out.clear();
    out.reserve(n + INLINE);
    let mask = (1 << bits) - 1;
    let mut prev = predecessor.unwrap_or(0);
    let mut j = mark;
    let is_xor = predecessor.is_some();
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        let next = if is_xor {
            let nx = (edge & mask) ^ prev;
            prev = j;
            nx
        } else {
            edge & mask
        };
        j = next;
        let len = lens[code];
        if len < LONG_LAZY {
            let take = usize::from(len).min(n - out.len());
            out.extend_from_slice(&inline16[code][..take]);
        } else if len == LONG_LAZY {
            let root_id = u32::from_le_bytes(inline16[code][..4].try_into().unwrap());
            let rlen = u32::from_le_bytes(inline16[code][4..8].try_into().unwrap()) as usize;
            let term = inline16[code][8];
            let r = (root_id - 257) as usize * 4;
            let start = out.len();
            if lazy_rules[r + 3] != u32::MAX {
                let p = (lazy_rules[r + 3] & 0x7fff_ffff) as usize;
                let take = rlen.min(n - out.len());
                out.extend_from_within(p..p + take);
            } else {
                expand_lazy_rule(lazy_rules, lazy_stack, root_id, out, n);
                if out.len() - start == rlen {
                    lazy_rules[r + 3] = 0x8000_0000 | (start as u32);
                }
            }
            if out.len() < n {
                out.push(term);
            }
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - out.len());
            out.extend_from_slice(&word[..take]);
        }
        if j == mark || out.len() >= n {
            break;
        }
    }
    out.truncate(out.len().min(n));
    repeat(n, out);
}

/// The walk over the retained rows from the marked one, each row's word appended;""",
    )
    # Patch lanes.rs with chunk-safe post-flush first_pos memoization directly in `out`!
    swap(
        src,
        "open/lanes.rs",
        "use super::{emit, long_word, repeat, INLINE, LONG};",
        "use super::{emit, emit_lazy, long_word, repeat, INLINE, LONG, LONG_LAZY};",
    )
    swap(
        src,
        "open/lanes.rs",
        """struct Lane {
    /// the lane's own fixed-size `SLAB`-byte buffer (always owned by one segment `seg`)
    slab: Box<[u8; SLAB]>,
    /// the next row
    j: u32,
    /// cursor within `slab` (`0..=SLAB`)
    off: u16,
    /// active segment index (`0..ANCHORS`)
    seg: u8,
}""",
        """struct Lane {
    slab: Box<[u8; SLAB]>,
    pending: Vec<(u32, u16)>,
    j: u32,
    off: u16,
    seg: u8,
}""",
    )
    swap(
        src,
        "open/lanes.rs",
        """struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],""",
        """struct Walk<'a> {
    edges: &'a [u32],
    spelling: &'a [u8],
    lazy_rules: &'a mut [u32],
    lazy_stack: &'a mut Vec<u32>,
    inline: &'a [[u8; INLINE]],
    lens: &'a [u8],""",
    )
    swap(
        src,
        "open/lanes.rs",
        """    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            return false;
        }
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        lane.off = 0;
        true
    }""",
        """    fn flush_full_chunk(&mut self, lane: &mut Lane) -> bool {
        if self.out.len() + SLAB > self.n || self.arena.chunk_seg.len() >= u16::MAX as usize {
            self.bad = true;
            lane.off = 0;
            lane.pending.clear();
            return false;
        }
        let chunk_base = self.out.len();
        self.out.extend_from_slice(&*lane.slab);
        self.arena.chunk_seg.push(lane.seg);
        for &(rule_id, slab_off) in &lane.pending {
            let r = (rule_id - 257) as usize * 4;
            if self.lazy_rules[r + 3] == u32::MAX {
                self.lazy_rules[r + 3] = 0x8000_0000 | (chunk_base + usize::from(slab_off)) as u32;
            }
        }
        lane.pending.clear();
        lane.off = 0;
        true
    }

    #[cold]
    #[inline(never)]
    fn emit_lazy_long(&mut self, lane: &mut Lane, code: usize) {
        let slot = &self.inline[code];
        let root_id = u32::from_le_bytes(slot[..4].try_into().unwrap());
        let rlen = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
        let term = slot[8];
        let r = (root_id - 257) as usize * 4;
        let tag = self.lazy_rules[r + 3];
        if tag != u32::MAX {
            // Chunk-safe post-flush back-copy directly from immutable `self.out`!
            let mut p = (tag & 0x7fff_ffff) as usize;
            let mut rem = rlen;
            while rem > 0 {
                let o = usize::from(lane.off);
                let take = rem.min(SLAB - o);
                lane.slab[o..o + take].copy_from_slice(&self.out[p..p + take]);
                let next_o = o + take;
                lane.off = next_o as u16;
                p += take;
                rem -= take;
                if next_o == SLAB && !self.flush_full_chunk(lane) {
                    return;
                }
            }
        } else {
            let start_o = usize::from(lane.off);
            let fits_in_slab = rlen <= SLAB - start_o;
            self.lazy_stack.clear();
            self.lazy_stack.push(root_id);
            while let Some(id) = self.lazy_stack.pop() {
                if id <= 256 {
                    let o = usize::from(lane.off);
                    lane.slab[o] = (id - 1) as u8;
                    let next_o = o + 1;
                    lane.off = next_o as u16;
                    if next_o == SLAB && !self.flush_full_chunk(lane) {
                        return;
                    }
                } else {
                    let cr = (id - 257) as usize * 4;
                    let ctag = self.lazy_rules[cr + 3];
                    if ctag >> 28 == 0 {
                        let slen = (ctag >> 24) as usize;
                        let bytes = (u128::from(self.lazy_rules[cr])
                            | (u128::from(self.lazy_rules[cr + 1]) << 32)
                            | (u128::from(self.lazy_rules[cr + 2]) << 64)
                            | (u128::from(ctag & 0x00ff_ffff) << 96))
                            .to_le_bytes();
                        let o = usize::from(lane.off);
                        if slen <= SLAB - o {
                            lane.slab[o..o + slen].copy_from_slice(&bytes[..slen]);
                            let next_o = o + slen;
                            lane.off = next_o as u16;
                            if next_o == SLAB && !self.flush_full_chunk(lane) {
                                return;
                            }
                        } else {
                            let mut s = &bytes[..slen];
                            while !s.is_empty() {
                                let co = usize::from(lane.off);
                                let take = s.len().min(SLAB - co);
                                lane.slab[co..co + take].copy_from_slice(&s[..take]);
                                let next_o = co + take;
                                lane.off = next_o as u16;
                                s = &s[take..];
                                if next_o == SLAB && !self.flush_full_chunk(lane) {
                                    return;
                                }
                            }
                        }
                    } else if ctag != u32::MAX {
                        let mut cp = (ctag & 0x7fff_ffff) as usize;
                        let mut crem = self.lazy_rules[cr + 2] as usize;
                        while crem > 0 {
                            let co = usize::from(lane.off);
                            let take = crem.min(SLAB - co);
                            lane.slab[co..co + take].copy_from_slice(&self.out[cp..cp + take]);
                            let next_o = co + take;
                            lane.off = next_o as u16;
                            cp += take;
                            crem -= take;
                            if next_o == SLAB && !self.flush_full_chunk(lane) {
                                return;
                            }
                        }
                    } else {
                        self.lazy_stack.push(self.lazy_rules[cr + 1]);
                        self.lazy_stack.push(self.lazy_rules[cr]);
                    }
                }
            }
            if fits_in_slab && usize::from(lane.off) == start_o + rlen && start_o + rlen < SLAB {
                lane.pending.push((root_id, start_o as u16));
            }
        }
        let o = usize::from(lane.off);
        lane.slab[o] = term;
        let next_o = o + 1;
        lane.off = next_o as u16;
        if next_o == SLAB {
            self.flush_full_chunk(lane);
        }
    }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """        if len != LONG && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else {
            self.spill_word(lane, code, len);
        }""",
        """        if len < LONG_LAZY && o <= SLAB - INLINE {
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            lane.off = (o + usize::from(len)) as u16;
        } else if len == LONG_LAZY {
            self.emit_lazy_long(lane, code);
        } else {
            self.spill_word(lane, code, len);
        }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """            lane.seg = self.next as u8;
            lane.off = 0;""",
        """            lane.seg = self.next as u8;
            lane.off = 0;
            lane.pending.clear();""",
    )
    swap(
        src,
        "open/lanes.rs",
        """        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
        }""",
        """        } else if off > 0 {
            match self.arena.push_tail(&lane.slab[..off]) {
                Some(span) => self.tail_span[seg] = span,
                None => self.bad = true,
            }
            lane.off = 0;
            lane.pending.clear();
        }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """                if len != LONG && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {""",
        """                if len < LONG_LAZY && o <= SLAB - INLINE {
                    lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                    off[i] = o + usize::from(len);
                } else if len == LONG_LAZY {
                    let slot = &inline[code];
                    let root_id = u32::from_le_bytes(slot[..4].try_into().unwrap());
                    let rlen = u32::from_le_bytes(slot[4..8].try_into().unwrap()) as usize;
                    let r = (root_id - 257) as usize * 4;
                    let tag = self.lazy_rules[r + 3];
                    if tag != u32::MAX && rlen + 1 <= SLAB - o {
                        let p = (tag & 0x7fff_ffff) as usize;
                        lanes[i].slab[o..o + rlen].copy_from_slice(&self.out[p..p + rlen]);
                        lanes[i].slab[o + rlen] = slot[8];
                        off[i] = o + rlen + 1;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.emit_lazy_long(&mut lanes[i], code);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {
                        lanes[i].j = j[i];
                        lanes[i].off = o as u16;
                        self.spill_word(&mut lanes[i], code, len);
                        off[i] = usize::from(lanes[i].off);
                        if self.bad {
                            break 'walk;
                        }
                    }
                } else {""",
    )
    swap(
        src,
        "open/lanes.rs",
        """pub(super) fn walk(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {""",
        """#[allow(clippy::too_many_arguments)]
pub(super) fn walk(
    edges: &mut [u32],
    spelling: &[u8],
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {
    let mut empty_rules = [];
    let mut empty_stack = Vec::new();
    walk_lazy(edges, spelling, &mut empty_rules, &mut empty_stack, inline, lens, n, mark, bits, arena, out);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn walk_lazy(
    edges: &mut [u32],
    spelling: &[u8],
    lazy_rules: &mut [u32],
    lazy_stack: &mut Vec<u32>,
    inline: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    arena: &mut Arena,
    out: &mut Vec<u8>,
) {""",
    )
    swap(
        src,
        "open/lanes.rs",
        """    let mut w = Walk {
        edges,
        spelling,
        inline,
        lens,""",
        """    let mut w = Walk {
        edges,
        spelling,
        lazy_rules,
        lazy_stack,
        inline,
        lens,""",
    )
    swap(
        src,
        "open/lanes.rs",
        """        let mut lane = Lane {
            slab,
            j: 0,
            off: 0,
            seg: 0,
        };""",
        """        let mut lane = Lane {
            slab,
            pending: Vec::new(),
            j: 0,
            off: 0,
            seg: 0,
        };""",
    )
    swap(
        src,
        "open/lanes.rs",
        """    if bad {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }""",
        """    if bad {
        emit_lazy(None, edges, &[], spelling, lazy_rules, lazy_stack, inline, lens, n, mark, bits, out);
        return;
    }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """    if cycle_bytes == 0 || cycle_bytes > n {
        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);
        return;
    }""",
        """    if cycle_bytes == 0 || cycle_bytes > n {
        emit_lazy(None, edges, &[], spelling, lazy_rules, lazy_stack, inline, lens, n, mark, bits, out);
        return;
    }""",
    )


def patch_absorb(src: Path, lanes: int, anchors: int, slab: int, quantum: int) -> None:
    """Replace open/lanes.rs walk with monoid absorbing-identity sentinel slab walk."""
    tpl = (P / "absorb_lanes.rs").read_text()
    tpl = (
        tpl.replace("__LANES__", str(lanes))
        .replace("__ANCHORS__", str(anchors))
        .replace("__SLAB__", str(slab))
        .replace("__QUANTUM__", str(quantum))
    )
    # Keep existing unit tests from src/open/lanes.rs? No, absorb_lanes.rs needs `&mut Vec` for inline/lens
    # Update open.rs call sites of lanes::walk to pass `&mut self.inline16, &mut self.lens`
    (src / "open" / "lanes.rs").write_text(tpl)
    swap(
        src,
        "open.rs",
        """            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &self.inline16,
                &self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );""",
        """            lanes::walk(
                &mut self.edges[..m],
                &self.spelling,
                &mut self.inline16,
                &mut self.lens,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );""",
    )


def patch_qd_absorb(src: Path, lanes: int, anchors: int, slab: int, quantum: int) -> None:
    """Replace open/lanes.rs with Quantum-Decoupled Absorbing-Identity slab walk (zero edits to open.rs!)."""
    tpl = (P / "quantum_absorb_lanes.rs").read_text()
    tpl = (
        tpl.replace("__LANES__", str(lanes))
        .replace("__ANCHORS__", str(anchors))
        .replace("__SLAB__", str(slab))
        .replace("__QUANTUM__", str(quantum))
    )
    (src / "open" / "lanes.rs").write_text(tpl)


def patch_l2_keepdict(src: Path) -> None:
    """Law 2 descriptor-attached terminal byte while KEEPING Dictionary::contents deduplication on LONG words."""
    patch_l2(src)
    # Restore contents deduplication for LONG_TERM (comparing word + terminal byte against existing LONG_TERM entries)
    swap(
        src,
        "open/endpoint.rs",
        """        if len == super::LONG_TERM {
            let code = self.insert(entry, len);
            if !self.pairs.is_empty() {
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
            }
            return code;
        }
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }
        let bytes = if len == LONG {
            &self.spelling[start..]
        } else {
            &entry[..len as usize]
        };
        let index = spelling_hash(&entry, len, bytes) as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == LONG {
                super::long_word(&self.inline16[old], self.spelling) == bytes
            } else {
                self.inline16[old] == entry
            };""",
        """        if self.contents.is_empty() {
            return self.insert(entry, len);
        }
        let bytes = if len >= super::LONG_TERM {
            super::long_word(&entry, self.spelling)
        } else {
            &entry[..len as usize]
        };
        let mut h = spelling_hash(&entry, if len >= super::LONG_TERM { LONG } else { len }, bytes);
        if len == super::LONG_TERM {
            h ^= (entry[8] as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        }
        let index = h as usize & (self.contents.len() - 1);
        let old = self.contents[index] as usize;
        let same = old != 0
            && self.lens[old] == len
            && if len == super::LONG_TERM {
                self.inline16[old][8] == entry[8]
                    && super::long_word(&self.inline16[old], self.spelling) == bytes
            } else if len == LONG {
                super::long_word(&self.inline16[old], self.spelling) == bytes
            } else {
                self.inline16[old] == entry
            };""",
    )


def build_arm(name: str) -> Path:
    arm_dir = BASE / name
    src = arm_dir / "src"
    if src.exists():
        shutil.rmtree(src)
    arm_dir.mkdir(parents=True, exist_ok=True)
    shutil.copytree(ROOT / "src", src)

    if name == "C":
        pass
    elif name == "L2":
        patch_l2(src)
    elif name == "L2_KeepDict":
        patch_l2_keepdict(src)
    elif name == "L6":
        patch_l6(src)
    elif name == "L0_4":
        patch_absorb(src, lanes=4, anchors=16, slab=4096, quantum=16)
    elif name == "L0_8_2K":
        patch_absorb(src, lanes=8, anchors=32, slab=2048, quantum=16)
    elif name == "L0_8_4K":
        patch_absorb(src, lanes=8, anchors=32, slab=4096, quantum=16)
    elif name == "QD_4_4K":
        patch_qd_absorb(src, lanes=4, anchors=16, slab=4096, quantum=32)
    elif name == "QD_4_4K_Q128":
        patch_qd_absorb(src, lanes=4, anchors=16, slab=4096, quantum=128)
    elif name == "QD_8_2K":
        patch_qd_absorb(src, lanes=8, anchors=32, slab=2048, quantum=32)
    elif name == "QD_8_4K":
        patch_qd_absorb(src, lanes=8, anchors=32, slab=4096, quantum=32)
    elif name == "QD_8_4K_A64":
        patch_qd_absorb(src, lanes=8, anchors=64, slab=4096, quantum=32)
    elif name == "QD_8_4K_A64_Q128":
        patch_qd_absorb(src, lanes=8, anchors=64, slab=4096, quantum=128)
    elif name == "QD_8_4K_A96":
        patch_qd_absorb(src, lanes=8, anchors=96, slab=4096, quantum=32)
    else:
        raise ValueError(f"unknown arm {name}")

    lib = arm_dir / f"libmibz2_{name}.rlib"
    exe = arm_dir / f"driver_{arm}" if False else arm_dir / f"driver_{name}"
    env = dict(os.environ, RUSTUP_AUTO_INSTALL="0")
    subprocess.run(
        ["rustc", *FLAGS, "--crate-type=rlib", "--crate-name=mibz2", src / "lib.rs", "-o", lib],
        check=True,
        env=env,
    )
    subprocess.run(
        ["rustc", *FLAGS, "-Clto=fat", "--extern", f"mibz2={lib}", P / "driver.rs", "-o", exe],
        check=True,
        env=env,
    )
    return exe


def patch_l2_on_absorb(src: Path) -> None:
    """Compose Law 2 descriptor-attached terminal byte with absorbing-identity slab walker."""
    # Patch open.rs, endpoint.rs, checks.rs, spirals.rs first (skipping lanes.rs)
    swap(
        src,
        "open.rs",
        "const LONG: u8 = u8::MAX;",
        """const LONG: u8 = u8::MAX;
const LONG_TERM: u8 = u8::MAX - 1;

#[inline(always)]
fn long_slot_term(start: u32, end: u32, term: u8) -> [u8; INLINE] {
    let mut slot = [0; INLINE];
    slot[..4].copy_from_slice(&start.to_le_bytes());
    slot[4..8].copy_from_slice(&end.to_le_bytes());
    slot[8] = term;
    slot
}""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        } else {
            let start = spelling.len() as u32;
            self.append(id, stack, spelling);
            spelling.push(byte);
            (super::long_slot(start, spelling.len() as u32), LONG)
        }""",
        """        } else {
            let r = self.rule(id);
            let tag = self.a[r + 3];
            let (start, end) = if tag != u32::MAX {
                let s = tag & 0x7fff_ffff;
                (s, s + self.a[r + 2])
            } else {
                let s = spelling.len() as u32;
                self.append(id, stack, spelling);
                (s, spelling.len() as u32)
            };
            (super::long_slot_term(start, end, byte), super::LONG_TERM)
        }""",
    )
    swap(
        src,
        "open/endpoint.rs",
        """        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }""",
        """        let start = self.spelling.len();
        let memoized = handle >> ID_BITS >= INLINE as u32 && e.a[e.rule(id) + 3] != u32::MAX;
        let (entry, len) = e.inline_word(handle, byte, self.stack, self.spelling);
        if len == super::LONG_TERM {
            let code = self.insert(entry, len);
            if !self.pairs.is_empty() {
                self.pairs[slot] = key;
                self.pairs[slot + 1] = code;
            }
            return code;
        }
        if self.contents.is_empty() {
            return self.insert(entry, len);
        }""",
    )
    swap(
        src,
        "open.rs",
        """        if len != LONG {
            // `at < n` here, so the copy ends within `n + 16`
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
        """        if len < LONG_TERM {
            out[at..at + INLINE].copy_from_slice(&inline16[code]);
            at += usize::from(len);
        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if len == LONG_TERM && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    swap(
        src,
        "open/lanes.rs",
        "use super::{emit, long_word, repeat, INLINE, LONG};",
        "use super::{emit, long_word, repeat, INLINE, LONG, LONG_TERM};",
    )
    swap(
        src,
        "open/lanes.rs",
        """    fn emit_long(&mut self, lane: &mut Lane, code: usize) {
        let mut word = long_word(&self.inline[code], self.spelling);
        let o = usize::from(lane.off);
        if word.len() < SLAB - o {
            lane.slab[o..o + word.len()].copy_from_slice(word);
            lane.off = (o + word.len()) as u16;
            return;
        }
        loop {
            let cur_o = usize::from(lane.off);
            let take = word.len().min(SLAB - cur_o);
            lane.slab[cur_o..cur_o + take].copy_from_slice(&word[..take]);
            let next_o = cur_o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                return;
            }
        }
    }""",
        """    fn emit_long(&mut self, lane: &mut Lane, code: usize, has_term: bool) {
        let mut word = long_word(&self.inline[code], self.spelling);
        let extra = usize::from(has_term);
        let o = usize::from(lane.off);
        if word.len() + extra < SLAB - o {
            lane.slab[o..o + word.len()].copy_from_slice(word);
            if has_term {
                lane.slab[o + word.len()] = self.inline[code][8];
            }
            lane.off = (o + word.len() + extra) as u16;
            return;
        }
        loop {
            let cur_o = usize::from(lane.off);
            let take = word.len().min(SLAB - cur_o);
            lane.slab[cur_o..cur_o + take].copy_from_slice(&word[..take]);
            let next_o = cur_o + take;
            lane.off = next_o as u16;
            word = &word[take..];
            if next_o == SLAB && !self.flush_full_chunk(lane) {
                return;
            }
            if word.is_empty() {
                break;
            }
        }
        if has_term {
            let cur_o = usize::from(lane.off);
            lane.slab[cur_o] = self.inline[code][8];
            let next_o = cur_o + 1;
            lane.off = next_o as u16;
            if next_o == SLAB {
                self.flush_full_chunk(lane);
            }
        }
    }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """        if len != LONG {
            let o = usize::from(lane.off);
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            let next_o = o + usize::from(len);
            if next_o < SLAB {
                lane.off = next_o as u16;
            } else {
                self.flush_overflow(lane, next_o);
            }
        } else {
            self.emit_long(lane, code);
        }""",
        """        if len < LONG_TERM {
            let o = usize::from(lane.off);
            lane.slab[o..o + INLINE].copy_from_slice(&self.inline[code]);
            let next_o = o + usize::from(len);
            if next_o < SLAB {
                lane.off = next_o as u16;
            } else {
                self.flush_overflow(lane, next_o);
            }
        } else {
            self.emit_long(lane, code, len == LONG_TERM);
        }""",
    )
    swap(
        src,
        "open/lanes.rs",
        """                    if len != LONG {
                        lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                        let next_o = o + usize::from(len);
                        if next_o < SLAB {
                            off[i] = next_o;
                        } else {
                            lanes[i].j = j[i];
                            if !self.flush_overflow(&mut lanes[i], next_o) {
                                break 'walk;
                            }
                            off[i] = usize::from(lanes[i].off);
                        }
                    } else {
                        let word = long_word(&inline[code], spelling);
                        let wlen = word.len();
                        if wlen < SLAB - o {
                            lanes[i].slab[o..o + wlen].copy_from_slice(word);
                            off[i] = o + wlen;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.emit_long(&mut lanes[i], code);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    }""",
        """                    if len < LONG_TERM {
                        lanes[i].slab[o..o + INLINE].copy_from_slice(&inline[code]);
                        let next_o = o + usize::from(len);
                        if next_o < SLAB {
                            off[i] = next_o;
                        } else {
                            lanes[i].j = j[i];
                            if !self.flush_overflow(&mut lanes[i], next_o) {
                                break 'walk;
                            }
                            off[i] = usize::from(lanes[i].off);
                        }
                    } else {
                        let word = long_word(&inline[code], spelling);
                        let wlen = word.len();
                        let has_term = len == LONG_TERM;
                        let extra = usize::from(has_term);
                        if wlen + extra < SLAB - o {
                            lanes[i].slab[o..o + wlen].copy_from_slice(word);
                            if has_term {
                                lanes[i].slab[o + wlen] = inline[code][8];
                            }
                            off[i] = o + wlen + extra;
                        } else {
                            lanes[i].j = j[i];
                            lanes[i].off = o as u16;
                            self.emit_long(&mut lanes[i], code, has_term);
                            off[i] = usize::from(lanes[i].off);
                            if self.bad {
                                break 'walk;
                            }
                        }
                    }""",
    )


def verify_arm(name: str, exe: Path, bz2: str, raw: str) -> None:
    for route in ["seq-x1", "w2-x1", "seq", "w2"]:
        out = subprocess.check_output([str(exe), name, route, bz2, raw], text=True).strip()
        assert out.startswith("VERIFY_OK"), f"{name} {route} failed: {out}"
    m = subprocess.check_output([str(exe), name, "malformed", bz2], text=True).strip()
    assert m.startswith("MALFORMED_OK"), f"{name} malformed failed: {m}"
    print(f"[VERIFIED] {name}: x1+x4 seq/w2 byte-exact + {m}", flush=True)


def run_child_with_rusage(cmd: list[str]) -> tuple[str, float]:
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    out = proc.stdout.read()
    err = proc.stderr.read()
    proc.stdout.close()
    proc.stderr.close()
    _, status, ru = os.wait4(proc.pid, 0)
    if not os.WIFEXITED(status) or os.WEXITSTATUS(status) != 0:
        raise RuntimeError(f"cmd failed ({status}): {cmd}\n{err}")
    cpu_ms = (ru.ru_utime + ru.ru_stime) * 1000.0
    return out.strip(), cpu_ms


def run_paired(arms: list[str], exes: dict[str, Path], routes: list[str], rounds: int, bz2: str, seed: int, out_tsv: Path) -> None:
    rng = random.Random(seed)
    rows = []
    out_tsv.parent.mkdir(parents=True, exist_ok=True)
    with out_tsv.open("w") as f:
        f.write("round\torder\tarm\troute\twall_ms\tticks\tproc_cpu_ms\thwm_kib\tbytes\tblocks\tfold\tworkers\tlazy\twindow\n")
        for r in range(1, rounds + 1):
            route_order = list(routes)
            rng.shuffle(route_order)
            for route in route_order:
                arm_order = list(arms)
                rng.shuffle(arm_order)
                for idx, arm in enumerate(arm_order):
                    line, proc_cpu_ms = run_child_with_rusage([str(exes[arm]), arm, route, bz2])
                    parts = line.split("\t")
                    rec = (r, idx, parts[0], parts[1], float(parts[2]), int(parts[3]), proc_cpu_ms, int(parts[4]), *parts[5:])
                    rows.append(rec)
                    f.write(
                        f"{r}\t{idx}\t{parts[0]}\t{parts[1]}\t{parts[2]}\t{parts[3]}\t{proc_cpu_ms:.3f}\t"
                        + "\t".join(parts[4:]) + "\n"
                    )
                    f.flush()
                    print(
                        f"r={r} {route:4s} {arm:12s} wall={float(parts[2]):8.2f} ms  "
                        f"proc_cpu={proc_cpu_ms:8.2f} ms  ticks={int(parts[3]):4d}  hwm={int(parts[4]):6d} KiB",
                        flush=True,
                    )

    # Summarize paired ratios against C
    print("\n=== PAIRED SUMMARY VS C ===", flush=True)
    print(f"{'route':6s} {'arm':12s} {'med_cpu':>9s} {'cpu/C':>8s} {'lo':>8s} {'hi':>8s} {'wins':>6s} {'wall/C':>8s} {'rss/C':>8s}", flush=True)
    for route in routes:
        c_by_r = {row[0]: row for row in rows if row[3] == route and row[2] == "C"}
        for arm in arms:
            a_by_r = {row[0]: row for row in rows if row[3] == route and row[2] == arm}
            cpus = [a_by_r[r][6] for r in sorted(a_by_r)]
            p_rat = sorted(a_by_r[r][6] / c_by_r[r][6] for r in sorted(a_by_r))
            w_rat = sorted(a_by_r[r][4] / c_by_r[r][4] for r in sorted(a_by_r))
            r_rat = sorted(a_by_r[r][7] / c_by_r[r][7] for r in sorted(a_by_r))
            wins = sum(1 for x in p_rat if x < 1.0)
            n = len(p_rat)
            lo_idx = 1 if n >= 7 else 0
            hi_idx = n - 2 if n >= 7 else n - 1
            print(
                f"{route:6s} {arm:12s} {statistics.median(cpus):9.2f} "
                f"{statistics.median(p_rat):8.4f} {p_rat[lo_idx]:8.4f} {p_rat[hi_idx]:8.4f} "
                f"{wins:2d}/{n:<3d} {statistics.median(w_rat):8.4f} {statistics.median(r_rat):8.4f}",
                flush=True,
            )


def main() -> None:
    cmd = sys.argv[1]
    bz2 = sys.argv[2]
    raw = sys.argv[3]
    arms = sys.argv[4].split(",")
    exes = {}
    reuse = os.environ.get("REUSE_BUILT") == "1"
    for arm in arms:
        exe = BASE / arm / f"driver_{arm}"
        if reuse and exe.exists():
            print(f"[REUSE] {arm}", flush=True)
            exes[arm] = exe
        else:
            print(f"[BUILD] {arm}...", flush=True)
            exes[arm] = build_arm(arm)
    if os.environ.get("SKIP_VERIFY") != "1":
        for arm in arms:
            verify_arm(arm, exes[arm], bz2, raw)
    out_override = os.environ.get("OUT_TSV")
    if cmd == "screen":
        rounds = int(sys.argv[5]) if len(sys.argv) > 5 else 7
        out_path = Path(out_override) if out_override else P / "results" / "stage1_screen.tsv"
        run_paired(arms, exes, ["seq"], rounds, bz2, 2026121201, out_path)
    elif cmd == "confirm":
        rounds = int(sys.argv[5]) if len(sys.argv) > 5 else 9
        routes = sys.argv[6].split(",") if len(sys.argv) > 6 else ["seq", "w2", "w3", "d8"]
        out_path = Path(out_override) if out_override else P / "results" / "stage2_confirm.tsv"
        run_paired(arms, exes, routes, rounds, bz2, 2026121202, out_path)


if __name__ == "__main__":
    main()
