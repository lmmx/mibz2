#!/usr/bin/env python3
"""Stage pinned commit 4d84d9448edd36b86dda62a448cad677af9017c6 with K1/K2 research kernels.
Never modifies repository src/. Every patch must match exactly once.
"""
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = ["Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "README.md", "src", "examples", "tests", "benches"]


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage_kernels: {path}: expected 1 match, found {n}: {old[:100]!r}")
    path.write_text(text.replace(old, new, 1))


def patch_lib(src: Path) -> None:
    lib = src / "lib.rs"
    once(lib, "pub mod bits;\n", "#[doc(hidden)]\npub mod kmem;\npub mod bits;\n")
    once(
        lib,
        "pub(crate) fn decode_parallel_shaped(",
        "#[doc(hidden)]\npub fn decode_parallel_fallback(data: &[u8], threads: usize) -> Result<Vec<u8>, Error> {\n"
        "    decode_parallel_shaped(data, threads, whole::Shape::for_input(data.len()))\n}\n\n"
        "pub(crate) fn decode_parallel_shaped(",
    )


def patch_program(src: Path) -> None:
    prog = src / "open" / "out_tail_tour" / "program.rs"
    old_emit = """    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                #[cfg(feature = "spell-inline-long")]
                {
                    d += super::spell_program_page(
                        raw,
                        dst.get_mut(d..)?,
                        &self.slots,
                        &self.widths,
                        &self.long,
                        k.avx2,
                    )?;
                }
                #[cfg(not(feature = "spell-inline-long"))]
                {
                    d += self.spell(raw, dst.get_mut(d..)?)?;
                }
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }"""

    new_emit = """    #[inline(never)]
    fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        match crate::kmem::arm() {
            1 => self.emit_k1_mpw128(scratch, dst, k),
            2 => self.emit_k2_tile_nt(scratch, dst, k),
            _ => self.emit_stock(scratch, dst, k),
        }
    }

    #[inline(never)]
    fn emit_stock(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                #[cfg(feature = "spell-inline-long")]
                {
                    d += super::spell_program_page(
                        raw,
                        dst.get_mut(d..)?,
                        &self.slots,
                        &self.widths,
                        &self.long,
                        k.avx2,
                    )?;
                }
                #[cfg(not(feature = "spell-inline-long"))]
                {
                    d += self.spell(raw, dst.get_mut(d..)?)?;
                }
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    #[inline(never)]
    fn emit_k1_mpw128(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        let mut prov_end = 0usize;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                crate::kmem::provision_chunk(dst, d, &mut prov_end);
                let words = if p == last {
                    count as usize
                } else {
                    PAGE_CODES
                };
                let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                let raw = scratch.get(start..start + words * 2)?;
                #[cfg(feature = "spell-inline-long")]
                {
                    d += super::spell_program_page(
                        raw,
                        dst.get_mut(d..)?,
                        &self.slots,
                        &self.widths,
                        &self.long,
                        k.avx2,
                    )?;
                }
                #[cfg(not(feature = "spell-inline-long"))]
                {
                    d += self.spell(raw, dst.get_mut(d..)?)?;
                }
                if d - at >= TILE {
                    sum = crc::update_with(sum, &dst[at..d], k);
                    at = d;
                }
                if p == last {
                    break;
                }
                p = self.arena.next_page[usize::from(p)];
            }
        }
        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    #[inline(never)]
    fn emit_k2_tile_nt(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        const HOT_TILE: usize = 64 << 10;
        const FLUSH_AT: usize = 32 << 10;
        thread_local! {
            static NT_TILE: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0u8; 64 << 10]);
        }
        NT_TILE.with(|cell| {
            let mut tile = cell.borrow_mut();
            if tile.len() < HOT_TILE {
                tile.resize(HOT_TILE, 0);
            }
            let mut d = 0usize;
            let mut used = 0usize;
            let mut sum = !0u32;
            for &(first, last, count) in &self.segments {
                let mut p = first;
                loop {
                    let words = if p == last {
                        count as usize
                    } else {
                        PAGE_CODES
                    };
                    let start = page_start(scratch.len(), p, U16_PAGE_BYTES);
                    let raw = scratch.get(start..start + words * 2)?;
                    let min_need = words.saturating_mul(INLINE);
                    if used > 0 && (used >= FLUSH_AT || used.saturating_add(min_need) > HOT_TILE) {
                        let out = dst.get_mut(d..d + used)?;
                        sum = crc::update_with(sum, &tile[..used], k);
                        crate::kmem::nt_copy_tile(out, &tile[..used], k.avx2);
                        d += used;
                        used = 0;
                    }
                    let cap = HOT_TILE.min(tile.len());
                    let wrote = {
                        #[cfg(feature = "spell-inline-long")]
                        {
                            super::spell_program_page(
                                raw,
                                &mut tile[used..cap],
                                &self.slots,
                                &self.widths,
                                &self.long,
                                k.avx2,
                            )
                        }
                        #[cfg(not(feature = "spell-inline-long"))]
                        {
                            self.spell(raw, &mut tile[used..cap])
                        }
                    };
                    if let Some(w) = wrote {
                        used += w;
                    } else {
                        // Rare oversized page (e.g. >32 KiB LONG words): flush any pending bytes,
                        // temporarily grow tile up to remaining block bytes, spell, and flush at once.
                        if used > 0 {
                            let out = dst.get_mut(d..d + used)?;
                            sum = crc::update_with(sum, &tile[..used], k);
                            crate::kmem::nt_copy_tile(out, &tile[..used], k.avx2);
                            d += used;
                            used = 0;
                        }
                        let rem = dst.len().checked_sub(d)?;
                        if tile.len() < rem {
                            tile.resize(rem, 0);
                        }
                        let w = {
                            #[cfg(feature = "spell-inline-long")]
                            {
                                super::spell_program_page(
                                    raw,
                                    &mut tile[..rem],
                                    &self.slots,
                                    &self.widths,
                                    &self.long,
                                    k.avx2,
                                )?
                            }
                            #[cfg(not(feature = "spell-inline-long"))]
                            {
                                self.spell(raw, &mut tile[..rem])?
                            }
                        };
                        let out = dst.get_mut(d..d + w)?;
                        sum = crc::update_with(sum, &tile[..w], k);
                        crate::kmem::nt_copy_tile(out, &tile[..w], k.avx2);
                        d += w;
                    }
                    if p == last {
                        break;
                    }
                    p = self.arena.next_page[usize::from(p)];
                }
            }
            if used > 0 {
                let out = dst.get_mut(d..d + used)?;
                sum = crc::update_with(sum, &tile[..used], k);
                crate::kmem::nt_copy_tile(out, &tile[..used], k.avx2);
                d += used;
            }
            crate::kmem::nt_fence(k.avx2);
            (d == self.len).then_some(!sum)
        })
    }"""
    once(prog, old_emit, new_emit)


def patch_contiguous(src: Path) -> None:
    c = src / "placed" / "contiguous.rs"
    once(c, "pub(crate) const MAX_OUTPUT: usize = 1 << 30;", "pub const MAX_OUTPUT: usize = 1 << 30;")
    once(c, "pub(crate) mod budget;", "pub mod budget;")

    old_finish = """        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }"""
    new_finish = """        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            if crate::kmem::arm() == 1 {
                let mut prov_end = 0usize;
                let mut off = 0usize;
                while off < dst.len() {
                    crate::kmem::provision_chunk(dst, off, &mut prov_end);
                    let end = (off + (128 << 10)).min(dst.len());
                    dst[off..end].copy_from_slice(&self.pre[off..end]);
                    off = end;
                }
            } else {
                dst.copy_from_slice(&self.pre);
            }
            return Some(sum);
        }"""
    once(c, old_finish, new_finish)

    old_lit = """        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }"""
    new_lit = """        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            if crate::kmem::arm() == 1 {
                let mut prov_end = 0usize;
                let mut off = 0usize;
                while off < dst.len() {
                    crate::kmem::provision_chunk(dst, off, &mut prov_end);
                    let end = (off + (128 << 10)).min(dst.len());
                    dst[off..end].copy_from_slice(&self.pre[off..end]);
                    off = end;
                }
            } else {
                dst.copy_from_slice(&self.pre);
            }
            return Some(sum);
        }"""
    once(c, old_lit, new_lit)

    old_rle = """        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                let stop = end + literal.len();
                dst.get_mut(end..stop)?.copy_from_slice(literal);
                end = stop;
            }
            let stop = end + 4 + extra as usize;
            dst.get_mut(end..stop)?.fill(byte);
            end = stop;
            src = from + 5;
            // CRC only complete tiles, up to the latest written byte.
            if end - at >= PAGE {
                let tiled = end / PAGE * PAGE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
        }
        let rest = self.pre.get(src..)?;
        if dst.len() - end != rest.len() {
            return None;
        }
        dst[end..].copy_from_slice(rest);"""

    new_rle = """        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        let mut prov_end = 0usize;
        let k1 = crate::kmem::arm() == 1;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                if k1 {
                    let mut loff = 0usize;
                    while loff < literal.len() {
                        crate::kmem::provision_chunk(dst, end, &mut prov_end);
                        let n = (128 << 10).min(literal.len() - loff);
                        dst.get_mut(end..end + n)?.copy_from_slice(&literal[loff..loff + n]);
                        end += n;
                        loff += n;
                    }
                } else {
                    let stop = end + literal.len();
                    dst.get_mut(end..stop)?.copy_from_slice(literal);
                    end = stop;
                }
            }
            let run_len = 4 + extra as usize;
            if k1 {
                crate::kmem::provision_chunk(dst, end, &mut prov_end);
            }
            let stop = end + run_len;
            dst.get_mut(end..stop)?.fill(byte);
            end = stop;
            src = from + 5;
            // CRC only complete tiles, up to the latest written byte.
            if end - at >= PAGE {
                let tiled = end / PAGE * PAGE;
                sum = crc::update_with(sum, &dst[at..tiled], k);
                at = tiled;
            }
        }
        let rest = self.pre.get(src..)?;
        if dst.len() - end != rest.len() {
            return None;
        }
        if k1 {
            let mut loff = 0usize;
            while loff < rest.len() {
                crate::kmem::provision_chunk(dst, end, &mut prov_end);
                let n = (128 << 10).min(rest.len() - loff);
                dst[end..end + n].copy_from_slice(&rest[loff..loff + n]);
                end += n;
                loff += n;
            }
        } else {
            dst[end..].copy_from_slice(rest);
        }"""
    once(c, old_rle, new_rle)

    budget = src / "placed" / "contiguous" / "budget.rs"
    helper = """

/// Kernel benchmark entry (`arm`: 0=K0_stock, 1=K1_chunked_mpw_128k, 2=K2_tile_nt_stream).
/// If `reuse` is `None`: first-call fresh (`try_zeroed` + `truncate` + `shrink_to_fit`).
/// If `reuse` is `Some(buf)`: allocates via `try_zeroed` on pass 0 (never `resize(0)`) and
/// reuses `buf` in place on pass 1+ without `shrink_to_fit`.
#[doc(hidden)]
pub fn probe_kernel_attempt(
    data: &[u8],
    workers: usize,
    limit: usize,
    arm: u8,
    reuse: Option<&mut Vec<u8>>,
) -> Option<(Option<Vec<u8>>, usize, usize)> {
    crate::kmem::ARM.store(arm, std::sync::atomic::Ordering::Relaxed);
    crate::kmem::reset_counters();
    let workers = workers.clamp(1, MAX_WORKERS);
    let bits = candidates(data, workers)?;
    let mut decode = Decode::new(data, &bits, 1)?;
    let shape = budget(data, &bits, &decode.levels, workers)?;
    if shape.capacity > limit {
        return None;
    }
    crate::kmem::set_capacity(shape.capacity);
    if let Some(dst) = reuse {
        if dst.capacity() < shape.capacity || dst.len() < shape.capacity {
            *dst = crate::demand_zero::try_zeroed(shape.capacity)?;
        }
        decode.decoders.resize_with(shape.workers, Decoder::default);
        let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst[..shape.capacity]))?;
        if state.need != 0 {
            return None;
        }
        let len = shape.capacity - state.tail.len();
        drop(state);
        return Some((None, len, shape.workers));
    }
    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;
    decode.decoders.resize_with(shape.workers, Decoder::default);
    let state = decode.epoch(State::fresh(bits.len()).rebind(&mut dst))?;
    if state.need != 0 {
        return None;
    }
    let len = shape.capacity - state.tail.len();
    drop(state);
    dst.truncate(len);
    dst.shrink_to_fit();
    Some((Some(dst), len, shape.workers))
}
"""
    budget.write_text(budget.read_text() + helper)


def main() -> None:
    dest, pin = Path(sys.argv[1]), sys.argv[2]
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    tar = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=tar, check=True)
    src = dest / "src"
    shutil.copy(HERE / "kmem.rs", src / "kmem.rs")
    patch_lib(src)
    patch_program(src)
    patch_contiguous(src)
    shutil.copy(HERE / "kernel_probe.rs", dest / "examples" / "kernel_probe.rs")
    print(f"staged kernels from {pin} into {dest}")


if __name__ == "__main__":
    main()
