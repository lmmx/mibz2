#!/usr/bin/env python3
"""Stage isolated copies of pinned master for zero-outq-transfer.

Usage:
  stage.py PIN ARM DEST

Arms:
  stock   Unmodified pinned master (Program::spell unchanged)
  arm_l   M3e only (#![forbid(unsafe_code)]): inline 32B/16B LONG copy in Program::spell
  arm_ls  M3e + SelfDesc16 (#![forbid(unsafe_code)]): inline LONG copy + slot[15] length tag
"""

import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent


def sub(text: str, old: str, new: str, what: str) -> str:
    """Replace an exact single occurrence or exit on mismatch."""
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {what}: expected 1 match, found {n}")
    return text.replace(old, new)


ZOT_DECODE_FN = r"""
/// Research entry (zero-outq-transfer staged copies only).
/// Charges fallback to `decode_parallel_shaped` on any refusal of `attempt_budget`.
pub fn zot_decode(data: &[u8], workers: usize) -> Result<(Vec<u8>, usize), crate::Error> {
    if let Some(out) = attempt_budget(data, workers, MAX_OUTPUT) {
        return Ok(out);
    }
    crate::decode_parallel_shaped(data, workers, crate::whole::Shape::for_input(data.len()))
        .map(|out| (out, 0))
}
"""

COPY_LONG_SAFE = r"""    /// Inline 32B/16B slice copy for LONG words (#![forbid(unsafe_code)]),
    /// avoiding GLIBC `memcpy@PLT` dispatch and caller-saved register spills in `'groups`.
    #[inline(always)]
    fn copy_long_safe(dst: &mut [u8], src: &[u8]) {
        let len = src.len();
        debug_assert_eq!(dst.len(), len);
        if len >= 16 {
            let mut i = 0usize;
            while i + 32 <= len {
                let chunk: &[u8; 32] = src[i..i + 32].try_into().unwrap();
                dst[i..i + 32].copy_from_slice(chunk);
                i += 32;
            }
            if i + 16 <= len {
                let chunk: &[u8; 16] = src[i..i + 16].try_into().unwrap();
                dst[i..i + 16].copy_from_slice(chunk);
            }
            let tail: &[u8; 16] = src[len - 16..len].try_into().unwrap();
            dst[len - 16..len].copy_from_slice(tail);
        } else {
            for (o, &b) in dst.iter_mut().zip(src.iter()) {
                *o = b;
            }
        }
    }
"""

PACK_SELF_DESC = r"""    #[inline]
    pub(crate) fn pack_self_desc(&mut self) {
        for (slot, wlen) in self.slots.iter_mut().zip(self.widths.iter_mut()) {
            if *wlen < INLINE as u8 {
                slot[INLINE - 1] = *wlen;
            } else if *wlen == INLINE as u8 {
                let start = self.long.len();
                self.long.extend_from_slice(slot);
                let mut ls = super::super::long_slot(start as u32, self.long.len() as u32);
                ls[INLINE - 1] = LONG;
                *slot = ls;
                *wlen = LONG;
            } else {
                slot[INLINE - 1] = LONG;
            }
        }
    }
"""


def stage(pin: str, arm: str, dest: pathlib.Path) -> None:
    """Export `pin` into `dest` and apply the isolated patch for `arm`."""
    if arm not in ("stock", "arm_l", "arm_ls"):
        sys.exit(f"stage: unknown arm {arm!r}")
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    repo = pathlib.Path(__file__).resolve().parents[3]
    archive = subprocess.run(
        ["git", "-C", str(repo), "archive", pin],
        check=True,
        stdout=subprocess.PIPE,
    )
    subprocess.run(
        ["tar", "-x", "-C", str(dest)],
        input=archive.stdout,
        check=True,
    )

    # Common research benchmark entrypoint (identical across all arms)
    budget_path = dest / "src/placed/contiguous/budget.rs"
    budget_src = budget_path.read_text()
    budget_src = sub(
        budget_src,
        "/// Direct measurement and refusal tests (test builds only).",
        ZOT_DECODE_FN + "\n/// Direct measurement and refusal tests (test builds only).",
        "budget.rs zot_decode",
    )
    budget_path.write_text(budget_src)

    lib_path = dest / "src/lib.rs"
    lib_src = lib_path.read_text()
    lib_src += "\n#[doc(hidden)]\npub use placed::contiguous::budget::zot_decode;\n"
    lib_path.write_text(lib_src)

    shutil.copy2(HERE / "zot_bench.rs", dest / "examples/zot_bench.rs")

    if arm == "stock":
        return

    prog_path = dest / "src/open/out_tail_tour/program.rs"
    prog_src = prog_path.read_text()

    if arm == "arm_l":
        prog_src = sub(
            prog_src,
            "    #[inline(never)]\n    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {",
            COPY_LONG_SAFE
            + "\n    #[inline(never)]\n    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {",
            "arm_l copy_long_safe",
        )
        prog_src = sub(
            prog_src,
            """                if len == LONG {
                    let bytes = long_word(&self.slots[w], &self.long);
                    dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);""",
            """                if len == LONG {
                    let bytes = long_word(&self.slots[w], &self.long);
                    Self::copy_long_safe(dst.get_mut(d..d + bytes.len())?, bytes);""",
            "arm_l groups LONG",
        )
        prog_src = sub(
            prog_src,
            """        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            let bytes = if len == LONG {
                long_word(&self.slots[w], &self.long)
            } else {
                &self.slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }""",
            """        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            if len == LONG {
                let bytes = long_word(&self.slots[w], &self.long);
                Self::copy_long_safe(dst.get_mut(d..d + bytes.len())?, bytes);
                d += bytes.len();
            } else {
                let bytes = &self.slots[w][..usize::from(len)];
                dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                d += bytes.len();
            }
        }""",
            "arm_l tail LONG",
        )
        prog_path.write_text(prog_src)
        return

    if arm == "arm_ls":
        prog_src = sub(
            prog_src,
            """        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.len = end;""",
            """        std::mem::swap(&mut self.slots, &mut o.inline16);
        std::mem::swap(&mut self.widths, &mut o.lens);
        std::mem::swap(&mut self.long, &mut o.spelling);
        self.pack_self_desc();
        self.len = end;""",
            "arm_ls capture pack_self_desc",
        )
        prog_src = sub(
            prog_src,
            "    #[inline(never)]\n    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {",
            COPY_LONG_SAFE
            + "\n"
            + PACK_SELF_DESC
            + "\n    #[inline(never)]\n    fn spell(&self, page: &[u8], dst: &mut [u8]) -> Option<usize> {",
            "arm_ls helpers",
        )
        prog_src = sub(
            prog_src,
            """                let w = usize::from(codes[i]);
                let len = self.widths[w];
                if len == LONG {
                    let bytes = long_word(&self.slots[w], &self.long);
                    dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                    d += bytes.len();
                    if d + (15 - i) * INLINE > dst.len() {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    dst[d..d + INLINE].copy_from_slice(&self.slots[w]);
                    d += usize::from(len);
                }""",
            """                let slot = &self.slots[usize::from(codes[i])];
                let len = slot[INLINE - 1];
                if len == LONG {
                    let bytes = long_word(slot, &self.long);
                    Self::copy_long_safe(dst.get_mut(d..d + bytes.len())?, bytes);
                    d += bytes.len();
                    if d + (15 - i) * INLINE > dst.len() {
                        pos += 2 * (i + 1);
                        break 'groups;
                    }
                } else {
                    dst[d..d + INLINE].copy_from_slice(slot);
                    d += usize::from(len);
                }""",
            "arm_ls groups body",
        )
        prog_src = sub(
            prog_src,
            """        for pair in page[pos..].chunks_exact(2) {
            let w = usize::from(u16::from_le_bytes([pair[0], pair[1]]));
            let len = self.widths[w];
            let bytes = if len == LONG {
                long_word(&self.slots[w], &self.long)
            } else {
                &self.slots[w][..usize::from(len)]
            };
            dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
            d += bytes.len();
        }""",
            """        for pair in page[pos..].chunks_exact(2) {
            let slot = &self.slots[usize::from(u16::from_le_bytes([pair[0], pair[1]]))];
            let len = slot[INLINE - 1];
            if len == LONG {
                let bytes = long_word(slot, &self.long);
                Self::copy_long_safe(dst.get_mut(d..d + bytes.len())?, bytes);
                d += bytes.len();
            } else {
                let bytes = &slot[..usize::from(len)];
                dst.get_mut(d..d + bytes.len())?.copy_from_slice(bytes);
                d += bytes.len();
            }
        }""",
            "arm_ls tail body",
        )
        prog_path.write_text(prog_src)

        checks_path = dest / "src/open/out_tail_tour/program/checks.rs"
        checks_src = checks_path.read_text()
        checks_src = sub(
            checks_src,
            "    p\n}\n\nfn reference(",
            "    p.pack_self_desc();\n    p\n}\n\nfn reference(",
            "arm_ls checks fixture",
        )
        checks_path.write_text(checks_src)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    stage(sys.argv[1], sys.argv[2], pathlib.Path(sys.argv[3]))
