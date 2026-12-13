"""Build isolated Track II scratch-overlay binaries outside repository `src/`."""

import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASE = ROOT / "target" / "side1-track2" / "build"
BIN = ROOT / "target" / "side1-track2" / "bin"

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "-Ctarget-cpu=native",
]


def call(args):
    """Run a subprocess command and echo it."""
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run(args, check=True)


def swap(path: Path, old: str, new: str, expected: int = 1) -> None:
    """Replace an exact expected number of occurrences in a scratch file."""
    text = path.read_text(encoding="utf-8")
    n = text.count(old)
    if n != expected:
        raise ValueError(f"{path}: expected {expected} match(es) for {old!r:.120}, found {n}")
    path.write_text(text.replace(old, new), encoding="utf-8")


def patch_overlay(src: Path) -> None:
    """Patch copied scratch src/ tree with safe Side-1 and G32 overlay modules."""
    # 1. Copy safe modules into scratch src/
    shutil.copy(HERE / "side1_control.rs", src / "open" / "side1_control.rs")
    ep_dir = src / "open" / "endpoint"
    ep_dir.mkdir(exist_ok=True)
    shutil.copy(HERE / "flat_arena.rs", ep_dir / "flat_arena.rs")

    # 2. Append side1_induce.rs to scratch endpoint.rs
    ep = src / "open" / "endpoint.rs"
    ep.write_text(
        ep.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "side1_induce.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 3. Patch scratch lanes.rs: add const FLAT_LONG: bool + append lanes_g32.rs
    lanes = src / "open" / "lanes.rs"
    swap(lanes, "struct Walk<'a> {", "struct Walk<'a, const FLAT_LONG: bool> {")
    swap(
        lanes,
        "impl Walk<'_> {",
        "impl<const FLAT_LONG: bool> Walk<'_, FLAT_LONG> {",
    )
    swap(
        lanes,
        """            if word.is_empty() {
                return;
            }
        }
    }""",
        """            if word.is_empty() {
                break;
            }
        }
        if FLAT_LONG && len == LONG {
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
        lanes,
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    if wlen <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        off[i] = o + wlen;
                    } else {""",
        """                } else if len == LONG {
                    let word = long_word(&inline[code], spelling);
                    let wlen = word.len();
                    let extra = usize::from(FLAT_LONG);
                    if wlen + extra <= SLAB - o {
                        lanes[i].slab[o..o + wlen].copy_from_slice(word);
                        if FLAT_LONG {
                            lanes[i].slab[o + wlen] = inline[code][8];
                        }
                        off[i] = o + wlen + extra;
                    } else {""",
    )
    swap(lanes, "pub(super) fn walk(", "pub(super) fn walk<const FLAT_LONG: bool>(")
    swap(lanes, "    let mut w = Walk {", "    let mut w = Walk::<FLAT_LONG> {")
    swap(
        lanes,
        "        emit(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        "        emit::<FLAT_LONG>(edges, &[], spelling, inline, lens, n, mark, bits, out);",
        expected=2,
    )
    lanes.write_text(
        lanes.read_text(encoding="utf-8")
        + "\n"
        + (HERE / "lanes_g32.rs").read_text(encoding="utf-8"),
        encoding="utf-8",
    )

    # 4. Wire modes 0..4 + Tour + G32 into scratch src/open.rs
    open_rs = src / "open.rs"
    swap(
        open_rs,
        "mod lanes;",
        "mod lanes;\npub mod side1_control;",
    )
    swap(
        open_rs,
        "    lanes: lanes::Arena,",
        """    lanes: lanes::Arena,
    tour: side1_control::Arena,
    side1: endpoint::Side1Scratch,
    g32_desc: Vec<u32>,
    g32_long: Vec<(u32, u32)>,
    active_mode: u8,
    flat_failed: bool,""",
    )
    swap(
        open_rs,
        """        let need = if INDUCE {
            self.arena_words(ns, m as usize)
        } else {
            4 * ns
        };""",
        """        let mode = if INDUCE { side1_control::induce_mode() } else { 0 };
        self.active_mode = mode;
        self.flat_failed = false;
        side1_control::record_open_entry();
        let need = if INDUCE {
            if mode != 0 {
                self.arena_words_flat(ns, m as usize)
            } else {
                self.arena_words(ns, m as usize)
            }
        } else {
            4 * ns
        };""",
    )
    swap(
        open_rs,
        """        self.bands.clear();
        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        """        self.bands.clear();
        if mode != 1 {
            self.spelling.clear();
            if INDUCE && mode == 0 && n >= 65_536 {
                self.spelling.reserve_exact(48 * 1024);
            }
        }""",
    )
    induce_old = """        let mut cursors = if INDUCE {
            #[cfg(feature = "a6b-endpoint-redesign")]
            if use_redesign {
                self.induced_redesigned(ns, n, &first, &mut write, &thin, &mut stats)
            } else {
                self.induced(ns, n, &thin, &mut stats)
            }
            #[cfg(not(feature = "a6b-endpoint-redesign"))]
            self.induced(ns, n, &thin, &mut stats)
        }"""
    induce_new = """        #[cfg(diag)]
        let t_induce = std::time::Instant::now();
        let mut cursors = if INDUCE {
            if mode != 0 {
                match self.induced_mode(mode, ns, n, &thin, &mut stats) {
                    Some((c, used_pool)) => {
                        #[cfg(diag)]
                        {
                            let ncodes = if matches!(mode, 4 | 5 | 6 | 8) {
                                self.g32_desc.len()
                            } else {
                                self.lens.len()
                            };
                            side1_control::record_diag_dict(ncodes, used_pool);
                        }
                        let _ = used_pool;
                        c
                    }
                    None => {
                        // Clean overflow fallback to stock ExprStore (`mode = 0`)!
                        side1_control::record_flat_overflow();
                        self.active_mode = 0;
                        self.spelling.clear();
                        let need_stock = self.arena_words(ns, m as usize);
                        if self.edges.len() < need_stock {
                            self.edges.resize(need_stock, 0);
                        }
                        let c = self.induced(ns, n, &thin, &mut stats);
                        #[cfg(diag)]
                        side1_control::record_diag_dict(self.lens.len(), self.spelling.len());
                        c
                    }
                }
            } else {
                let c = self.induced(ns, n, &thin, &mut stats);
                #[cfg(diag)]
                side1_control::record_diag_dict(self.lens.len(), self.spelling.len());
                c
            }
        }"""
    swap(open_rs, induce_old, induce_new)

    swap(
        open_rs,
        """        stats.bands = self.bands.len();
        // the image order and the arena are dead from here: `edges` is written over them
        #[cfg(test)]
        if self.endpoint.clobber == endpoint::Clobber::AllBeforeWire {
            self.edges.fill(0xA5A5_A5A5);
        }
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let wide = self.lens.len() - 1 > (u32::MAX >> bits) as usize;""",
        """        #[cfg(diag)]
        let induce_ns = t_induce.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_wire = std::time::Instant::now();
        stats.bands = self.bands.len();
        let bits = (u32::BITS - (m - 1).leading_zeros()).max(1);
        let is_g32 = matches!(self.active_mode, 4 | 5 | 6 | 8);
        let num_words = if is_g32 {
            self.g32_desc.len()
        } else {
            self.lens.len()
        };
        let wide = num_words - 1 > (u32::MAX >> bits) as usize;""",
    )
    swap(
        open_rs,
        "        let xor = !lanes::fits(wide, self.lens.len(), m, bits);",
        "        let xor = !is_g32 && !lanes::fits(wide, num_words, m, bits);",
    )
    swap(
        open_rs,
        "        (stats, mark, bits)\n    }",
        """        #[cfg(diag)]
        let wire_ns = t_wire.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        side1_control::record_diag_stages(0, induce_ns, wire_ns, 0);
        (stats, mark, bits)
    }""",
    )
    swap(
        open_rs,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        #[cfg(diag)]
        let t_c = std::time::Instant::now();
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        #[cfg(diag)]
        let construct_ns = t_c.elapsed().as_nanos() as u64;
        #[cfg(diag)]
        let t_w = std::time::Instant::now();
        self.walk(n, stats.retained, mark, bits, out);
        #[cfg(diag)]
        side1_control::record_diag_stages(construct_ns, 0, 0, t_w.elapsed().as_nanos() as u64);
        Some(stats)""",
    )

    walk_old = """    /// The walk from the marked row using the constructed dictionary: the block's bytes into `out`
    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        #[cfg(feature = "ideal-construction")]
        let t_walk = std::time::Instant::now();
        if use_lanes {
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
        }
        #[cfg(feature = "ideal-construction")]
        crate::ideal::construction::record_walk(
            use_lanes,
            t_walk.elapsed().as_nanos().min(u64::MAX as u128) as u64,
        );
    }"""

    walk_new = """    fn walk(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        match self.active_mode {
            0 => self.walk_inner::<false>(n, m, mark, bits, out),
            1 | 2 | 3 | 7 => self.walk_inner::<true>(n, m, mark, bits, out),
            4 | 5 | 6 | 8 => self.walk_g32_dispatch(n, m, mark, bits, out),
            _ => unreachable!(),
        }
    }

    fn walk_g32_dispatch(&mut self, n: usize, m: usize, mark: u32, bits: u32, out: &mut Vec<u8>) {
        if self.tour.try_walk_g32(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.g32_desc,
            &self.g32_long,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.g32_desc.len(), m as u32, bits);
        if use_lanes {
            side1_control::record_lanes_walk();
            lanes::walk_g32(
                &mut self.edges[..m],
                &self.spelling,
                &self.g32_desc,
                &self.g32_long,
                n,
                mark,
                bits,
                &mut self.lanes,
                out,
            );
        } else {
            side1_control::record_fallback_walk();
            emit_g32(
                &self.edges[..m],
                &self.extra,
                &self.spelling,
                &self.g32_desc,
                &self.g32_long,
                n,
                mark,
                bits,
                out,
            );
        }
    }

    fn walk_inner<const FLAT_LONG: bool>(
        &mut self,
        n: usize,
        m: usize,
        mark: u32,
        bits: u32,
        out: &mut Vec<u8>,
    ) {
        if self.tour.try_walk::<FLAT_LONG>(
            &mut self.edges[..m],
            self.predecessor.is_none() && self.extra.is_empty(),
            mark,
            bits,
            &self.inline16,
            &self.lens,
            &self.spelling,
            n,
            out,
        ) {
            return;
        }
        let use_lanes = self.predecessor.is_none()
            && lanes::fits(!self.extra.is_empty(), self.lens.len(), m as u32, bits);
        if use_lanes {
            side1_control::record_lanes_walk();
            lanes::walk::<FLAT_LONG>(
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
            side1_control::record_fallback_walk();
            walk_slices::<FLAT_LONG>(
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
        }
    }"""
    swap(open_rs, walk_old, walk_new)

    swap(
        open_rs,
        """fn walk_slices(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
        """fn walk_slices<const FLAT_LONG: bool>(
    predecessor: Option<u32>,
    edges: &[u32],
    extra: &[u32],
    spelling: &[u8],
    inline16: &[[u8; INLINE]],
    lens: &[u8],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    if let Some(before) = predecessor {
        emit_bidirectional::<FLAT_LONG>(edges, spelling, inline16, lens, n, mark, before, bits, out);
        return;
    }
    emit::<FLAT_LONG>(edges, extra, spelling, inline16, lens, n, mark, bits, out);
}""",
    )
    swap(
        open_rs,
        "fn emit(\n    edges: &[u32],",
        "fn emit<const FLAT_LONG: bool>(\n    edges: &[u32],",
    )
    swap(
        open_rs,
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
        }""",
        """        } else {
            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if FLAT_LONG && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }
        }""",
    )
    swap(
        open_rs,
        "fn emit_bidirectional(\n    edges: &[u32],",
        "fn emit_bidirectional<const FLAT_LONG: bool>(\n    edges: &[u32],",
    )
    # In emit_bidirectional, append inline[c][8] after long words when FLAT_LONG is true
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
        }""",
        """            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if FLAT_LONG && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }
        }""",
    )
    swap(
        open_rs,
        """            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }""",
        """            if FLAT_LONG && lb == LONG {
                if hi > lo {
                    hi -= 1;
                    out[hi] = inline[cb][8];
                }
            }
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;
        }""",
    )

    # Append emit_g32 to open.rs
    emit_g32_code = """
#[allow(clippy::too_many_arguments)]
fn emit_g32(
    edges: &[u32],
    extra: &[u32],
    pool: &[u8],
    desc: &[u32],
    g32_long: &[(u32, u32)],
    n: usize,
    mark: u32,
    bits: u32,
    out: &mut Vec<u8>,
) {
    out.resize(n + 32, 0);
    let mut at = 0usize;
    let mask = (1 << bits) - 1;
    let mut j = mark;
    for _ in 0..edges.len() {
        let edge = edges[j as usize];
        let code = if extra.is_empty() {
            edge >> bits
        } else {
            extra[j as usize]
        } as usize;
        j = edge & mask;
        let cmd = desc[code];
        let len = (cmd & 63) as usize;
        if len != 0 {
            let p = (cmd >> 6) as usize;
            out[at..at + 32].copy_from_slice(&pool[p..p + 32]);
            at += len;
        } else {
            let (p, wlen) = g32_long[(cmd >> 6) as usize];
            let (p, wlen) = (p as usize, wlen as usize);
            let take = wlen.min(n - at);
            out[at..at + take].copy_from_slice(&pool[p..p + take]);
            at += take;
        }
        if j == mark || at >= n {
            break;
        }
    }
    out.truncate(at.min(n));
    repeat(n, out);
}
"""
    open_rs.write_text(open_rs.read_text(encoding="utf-8") + emit_g32_code, encoding="utf-8")

    # Expose `open::side1_control` from lib.rs
    lib_rs = src / "lib.rs"
    swap(lib_rs, "mod open;", "pub mod open;")


def build_variant(name: str, diag: bool) -> Path:
    """Build bench or diag scratch-overlay libmibz2 and driver binaries."""
    work = BASE / name
    if work.exists():
        shutil.rmtree(work)
    work.mkdir(parents=True)
    src = work / "src"
    shutil.copytree(ROOT / "src", src)
    patch_overlay(src)

    rlib = work / "libmibz2.rlib"
    cmd = [
        "rustc",
        *COMMON_FLAGS,
        "--crate-type=rlib",
        "--crate-name=mibz2",
        "-L",
        f"dependency={ROOT / 'target' / 'release' / 'deps'}",
    ]
    if diag:
        cmd.extend(["--cfg", "diag"])
    cmd.extend([str(src / "lib.rs"), "-o", str(rlib)])
    call(cmd)

    BIN.mkdir(parents=True, exist_ok=True)
    exe = BIN / f"driver_{name}"
    cmd2 = [
        "rustc",
        *COMMON_FLAGS,
        "-L",
        f"dependency={ROOT / 'target' / 'release' / 'deps'}",
        "--extern",
        f"mibz2={rlib}",
    ]
    if diag:
        cmd2.extend(["--cfg", "diag"])
    cmd2.extend([str(HERE / "driver_track2.rs"), "-o", str(exe)])
    call(cmd2)

    rescue_src = HERE / "driver_rescue.rs"
    if rescue_src.exists():
        exe_r = BIN / f"driver_rescue_{name}"
        cmd3 = [
            "rustc",
            *COMMON_FLAGS,
            "-L",
            f"dependency={ROOT / 'target' / 'release' / 'deps'}",
            "--extern",
            f"mibz2={rlib}",
        ]
        if diag:
            cmd3.extend(["--cfg", "diag"])
        cmd3.extend([str(rescue_src), "-o", str(exe_r)])
        call(cmd3)
    return exe


def main():
    """Build both bench and diag Track II and rescue binaries."""
    build_variant("bench", diag=False)
    build_variant("diag", diag=True)
    print("Track II binaries built successfully in", BIN)


if __name__ == "__main__":
    main()
