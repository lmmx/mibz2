"""Isolated overlay builder for simd-cert-stripe-pool (zero edits to repository src/)."""

import shutil
import subprocess
import sys
from pathlib import Path

PROBE_DIR = Path(__file__).resolve().parent
ROOT = PROBE_DIR.parents[2]
REF_PROBE = ROOT / "research" / "composition-probes" / "pool-vs-reader-regime"
OUT = ROOT / "target" / "simd-cert-stripe-pool"
OUT.mkdir(parents=True, exist_ok=True)

COMMON_FLAGS = [
    "--edition=2021",
    "-Copt-level=3",
    "-Ccodegen-units=1",
    "--cfg",
    'feature="pooled-division"',
]


def call(cmd):
    """Run a command and fail fast on non-zero exit."""
    subprocess.run([str(c) for c in cmd], check=True)


def swap(path: Path, old: str, new: str):
    """Replace a unique substring in path."""
    text = path.read_text()
    cnt = text.count(old)
    if cnt != 1:
        raise ValueError(f"{path}: expected 1 match for snippet, got {cnt}:\n{old[:120]}")
    path.write_text(text.replace(old, new))


def between(path: Path, start: str, end: str, replacement: str):
    """Replace the slice from start up to end with replacement."""
    text = path.read_text()
    i = text.index(start)
    j = text.index(end, i)
    path.write_text(text[:i] + replacement + text[j:])


def prepare_tree(name: str) -> Path:
    """Copy repository src/ into an isolated build tree and inject simd_cert_pool.rs."""
    dst = OUT / f"src-{name}"
    if dst.exists():
        shutil.rmtree(dst)
    shutil.copytree(ROOT / "src", dst)
    shutil.copy(PROBE_DIR / "simd_cert_pool.rs", dst / "simd_cert_pool.rs")
    with (dst / "lib.rs").open("a") as f:
        f.write('\n#[cfg(feature = "pooled-division")]\npub mod simd_cert_pool;\n')
    return dst


def patch_sentinel(src: Path):
    """Apply absorbing-sentinel tour overlay (reusing verified #3070 sentinel.rs)."""
    shutil.copy(REF_PROBE / "sentinel.rs", src / "open" / "sentinel.rs")
    swap(
        src / "open.rs",
        "    lanes: lanes::Arena,",
        "    lanes: lanes::Arena,\n    tour: sentinel::Arena,",
    )
    site = "        let use_lanes = self.predecessor.is_none()"
    swap(
        src / "open.rs",
        site,
        """        if self.tour.try_walk(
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
"""
        + site,
    )
    with (src / "open.rs").open("a") as f:
        f.write("\npub mod sentinel;\n")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub use open::sentinel::{configure, stats};\n")


def patch_flat(src: Path):
    """Apply immediate flat spelling overlay (reusing verified #3070 flat_arena.rs)."""
    ep = src / "open" / "endpoint.rs"
    swap(
        ep,
        "    a: &'a mut [u32],\n    base:",
        "    a: &'a mut [u32],\n    tape: Flat<'a>,\n    base:",
    )
    swap(ep, "(1 << ID_BITS) | (u32::from(byte) + 1)", "flat_atom(byte)")
    between(
        ep,
        "        let id = ((self.top - self.base)",
        "    /// `word` repeated",
        "        self.tape.put(left, right)\n    }\n\n",
    )
    swap(
        ep,
        "            endpoint,\n            bands,",
        "            endpoint,\n            failed,\n            bands,",
    )
    swap(
        ep,
        "            a: arena,\n            base: 0,",
        "            a: arena,\n            tape: Flat::create(spelling),\n            base: 0,",
    )
    between(
        ep,
        "        let room = if SPIRALS",
        "            let (x, y) = (L::prev",
        "        let done = loop {\n            if left == 0 {\n                break true;\n            }\n",
    )
    between(
        ep,
        "        while !if spirals {",
        "        stats.steps = steps;",
        """        if spirals {
            e.eliminate::<true>(&mut remaining, &mut steps);
        } else {
            e.eliminate::<false>(&mut remaining, &mut steps);
        }
""",
    )
    between(
        ep,
        "        // After elimination the strip/order prefix",
        "        let mut cursors = [0; 256];",
        "        begin_inline(if n >= 65_536 { 1536 } else { 0 }, inline16, lens);\n",
    )
    between(
        ep,
        "                if node_word != 0 {",
        "                bands.push(Band::new",
        "                let code = e.tape.seal(node_word, a as u8, inline16, lens);\n",
    )
    swap(
        ep,
        "        assert_eq!(id, 0);\n        cursors",
        "        assert_eq!(id, 0);\n        *failed = e.tape.failed;\n        cursors",
    )
    with ep.open("a") as f:
        f.write("\n" + (REF_PROBE / "flat_arena.rs").read_text())

    op = src / "open.rs"
    swap(op, "pub struct Kernel {", "pub struct Kernel {\n    failed: bool,")
    swap(
        op,
        """        self.spelling.clear();
        if INDUCE && n >= 65_536 {
            self.spelling.reserve_exact(48 * 1024);
        }""",
        "        if !INDUCE { self.spelling.clear(); }",
    )
    swap(
        op,
        """        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
        """        self.failed = false;
        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>(
            records, injective, n as u32, p, limit, cap, out,
        )?;
        if self.failed {
            sentinel::note_flat_fallback();
            out.clear();
            return None;
        }
        self.walk(n, stats.retained, mark, bits, out);
        Some(stats)""",
    )
    swap(
        op,
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;""",
        """            let word = long_word(&inline16[code], spelling);
            let take = word.len().min(n - at);
            out[at..at + take].copy_from_slice(&word[..take]);
            at += take;
            if cfg!(flat_terminal) && at < n {
                out[at] = inline16[code][8];
                at += 1;
            }""",
    )
    swap(
        op,
        """            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;""",
        """            let word = if lf == LONG {
                long_word(&inline[cf], spelling)
            } else {
                &inline[cf][..usize::from(lf)]
            };
            let take = word.len().min(hi - lo);
            out[lo..lo + take].copy_from_slice(&word[..take]);
            lo += take;
            if cfg!(flat_terminal) && lf == LONG && lo < hi {
                out[lo] = inline[cf][8];
                lo += 1;
            }""",
    )
    swap(
        op,
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
        """            let word = if lb == LONG {
                long_word(&inline[cb], spelling)
            } else {
                &inline[cb][..usize::from(lb)]
            };
            if cfg!(flat_terminal) && lb == LONG && lo < hi {
                hi -= 1;
                out[hi] = inline[cb][8];
            }
            let take = word.len().min(hi - lo);
            out[hi - take..hi].copy_from_slice(&word[word.len() - take..]);
            hi -= take;""",
    )
    ln = src / "open" / "lanes.rs"
    swap(
        ln,
        """            if word.is_empty() {
                return;
            }
        }
    }""",
        """            if word.is_empty() {
                break;
            }
        }
        if cfg!(flat_terminal) && len == LONG {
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


def compile_variant(name: str, src: Path, extra_lib_flags=(), extra_bin_flags=(), skip_rlib=False):
    """Compile isolated mibz2 rlib (-Copt-level=3 -Ccodegen-units=1) and driver binary (-Clto=thin)."""
    lib = OUT / f"lib{name}.rlib"
    if not (skip_rlib and lib.exists()):
        call(
            [
                "rustc",
                *COMMON_FLAGS,
                *extra_lib_flags,
                "-A",
                "unused",
                "--crate-type=rlib",
                "--crate-name=mibz2",
                src / "lib.rs",
                "-o",
                lib,
            ]
        )
    call(
        [
            "rustc",
            *COMMON_FLAGS,
            *extra_bin_flags,
            "-Clto=thin",
            "--extern",
            f"mibz2={lib}",
            PROBE_DIR / "driver.rs",
            "-o",
            OUT / name,
        ]
    )


def main():
    """Build expr (C/T) and flat (F/FT) binaries into target/simd-cert-stripe-pool."""
    targets = set(sys.argv[1:]) or {"expr", "flat"}
    if "expr" in targets:
        s = prepare_tree("expr")
        patch_sentinel(s)
        compile_variant("expr", s, extra_bin_flags=("--cfg", "overlay"))
    if "flat" in targets:
        s = prepare_tree("flat")
        patch_sentinel(s)
        patch_flat(s)
        compile_variant(
            "flat",
            s,
            extra_lib_flags=("--cfg", "flat_terminal"),
            extra_bin_flags=("--cfg", "overlay", "--cfg", "flat_mode"),
        )


if __name__ == "__main__":
    main()
