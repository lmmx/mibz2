#!/usr/bin/env python3
"""Stage exact v0.5.35 source with the three matched direct-route arms:

  0 = direct-plain       (unmodified decode_parallel direct route)
  1 = direct-mpw-block   (#3871 whole-block MADV_POPULATE_WRITE in Work::Finish)
  2 = direct-mpw-128k    (128 KiB chunked MADV_POPULATE_WRITE in Program::emit_chunked & Buffer::finish)

Never modifies repository src/. Every patch uses an exact single-match replacement so a moved
direct route fails loudly here.
"""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
INPUTS = [
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
    "src",
    "examples",
    "tests",
    "benches",
]


def once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    n = text.count(old)
    if n != 1:
        sys.exit(f"stage: {path}: expected 1 match, found {n}: {old[:90]!r}")
    path.write_text(text.replace(old, new, 1))


def patch_lib(src: Path) -> None:
    lib = src / "lib.rs"
    once(lib, "pub mod bits;\n", "#[doc(hidden)]\npub mod prov128;\npub mod bits;\n")
    once(
        lib,
        "    let workers = parallel::whole_output_workers_here(threads, Kernels::detect())?;\n"
        "    placed::contiguous::budget::attempt_budget(data, workers, placed::contiguous::MAX_OUTPUT)\n",
        "    let workers = match prov128::forced() {\n"
        "        Some(n) => n,\n"
        "        None => parallel::whole_output_workers_here(threads, Kernels::detect())?,\n"
        "    };\n"
        "    let out = placed::contiguous::budget::attempt_budget(\n"
        "        data,\n"
        "        workers,\n"
        "        placed::contiguous::MAX_OUTPUT,\n"
        "    );\n"
        "    prov128::DIRECT.store(out.is_some(), std::sync::atomic::Ordering::Relaxed);\n"
        "    out\n",
    )


def patch_program(src: Path) -> None:
    prog = src / "open" / "out_tail_tour" / "program.rs"
    once(
        prog,
        "    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {\n"
        "        if self.len != dst.len() {\n"
        "            return None;\n"
        "        }\n"
        "        self.emit(scratch, dst, kernels)\n"
        "    }\n",
        "    pub(crate) fn finish(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {\n"
        "        if self.len != dst.len() {\n"
        "            return None;\n"
        "        }\n"
        "        self.emit(scratch, dst, kernels)\n"
        "    }\n\n"
        "    pub(crate) fn finish_chunked(&self, scratch: &[u8], dst: &mut [u8], kernels: Kernels) -> Option<u32> {\n"
        "        if self.len != dst.len() {\n"
        "            return None;\n"
        "        }\n"
        "        self.emit_chunked(scratch, dst, kernels)\n"
        "    }\n",
    )
    old_tail = """        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    // Each vector store can overshoot"""
    new_tail = """        sum = crc::update_with(sum, &dst[at..d], k);
        (d == self.len).then_some(!sum)
    }

    /// Identical to `emit`, with 128 KiB inward page-aligned `MADV_POPULATE_WRITE` ahead of `d`.
    #[inline(never)]
    fn emit_chunked(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {
        let mut d = 0;
        let mut at = 0;
        let mut sum = !0;
        let mut prov_end = 0usize;
        for &(first, last, count) in &self.segments {
            let mut p = first;
            loop {
                crate::prov128::provision_chunk(dst, d, &mut prov_end);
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

    // Each vector store can overshoot"""
    once(prog, old_tail, new_tail)


def patch_contiguous(src: Path) -> None:
    c = src / "placed" / "contiguous.rs"
    old_finish = """impl Buffer {
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return prog.finish(&self.pre, dst, k);
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            dst.copy_from_slice(&self.pre);
            return Some(sum);
        }
        // We own the complete range. No ring boundary can interrupt
        // a run or require resuming a partial literal in the next piece.
        let (mut src, mut end, mut at) = (0, 0, 0);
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
        dst[end..].copy_from_slice(rest);
        Some(!crc::update_with(sum, &dst[at..], k))
    }
}"""
    new_finish = """impl Buffer {
    #[cfg(test)]
    fn finish(&self, dst: &mut [u8], k: Kernels) -> Option<u32> {
        self.finish_with(dst, k, false)
    }

    fn finish_with(&self, dst: &mut [u8], k: Kernels, chunked: bool) -> Option<u32> {
        if let Some(sum) = self.settled_crc {
            if self.pre.len() != dst.len() {
                return None;
            }
            if chunked {
                let mut prov_end = 0usize;
                let mut off = 0usize;
                while off < dst.len() {
                    crate::prov128::provision_chunk(dst, off, &mut prov_end);
                    let end = (off + (128 << 10)).min(dst.len());
                    dst[off..end].copy_from_slice(&self.pre[off..end]);
                    off = end;
                }
            } else {
                dst.copy_from_slice(&self.pre);
            }
            return Some(sum);
        }
        #[cfg(feature = "out-scratch-flat")]
        if let Some(prog) = &self.program {
            if prog.len != 0 {
                return if chunked {
                    prog.finish_chunked(&self.pre, dst, k)
                } else {
                    prog.finish(&self.pre, dst, k)
                };
            }
        }
        // A literal block is already contiguous. Read the CRC from hot
        // scratch instead of rereading the newly faulted destination.
        if self.runs.is_empty() {
            if self.pre.len() != dst.len() {
                return None;
            }
            let sum = !crc::update_with(!0, &self.pre, k);
            if chunked {
                let mut prov_end = 0usize;
                let mut off = 0usize;
                while off < dst.len() {
                    crate::prov128::provision_chunk(dst, off, &mut prov_end);
                    let end = (off + (128 << 10)).min(dst.len());
                    dst[off..end].copy_from_slice(&self.pre[off..end]);
                    off = end;
                }
            } else {
                dst.copy_from_slice(&self.pre);
            }
            return Some(sum);
        }
        // We own the complete range. No ring boundary can interrupt
        // a run or require resuming a partial literal in the next piece.
        let (mut src, mut end, mut at) = (0, 0, 0);
        let mut sum = !0;
        let mut prov_end = 0usize;
        for &(offset, byte, extra) in &self.runs {
            let from = offset as usize;
            let literal = self.pre.get(src..from)?;
            if !literal.is_empty() {
                if chunked {
                    let mut loff = 0usize;
                    while loff < literal.len() {
                        crate::prov128::provision_chunk(dst, end, &mut prov_end);
                        let n = (128 << 10).min(literal.len() - loff);
                        dst.get_mut(end..end + n)?
                            .copy_from_slice(&literal[loff..loff + n]);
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
            if chunked {
                crate::prov128::provision_chunk(dst, end, &mut prov_end);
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
        if chunked {
            let mut loff = 0usize;
            while loff < rest.len() {
                crate::prov128::provision_chunk(dst, end, &mut prov_end);
                let n = (128 << 10).min(rest.len() - loff);
                dst[end..end + n].copy_from_slice(&rest[loff..loff + n]);
                end += n;
                loff += n;
            }
        } else {
            dst[end..].copy_from_slice(rest);
        }
        Some(!crc::update_with(sum, &dst[at..], k))
    }
}"""
    once(c, old_finish, new_finish)

    once(
        c,
        "struct Pool<'a> {\n    state: Mutex<State<'a>>,\n    moved: Condvar,\n    window: usize,\n}\n",
        "struct Pool<'a> {\n    state: Mutex<State<'a>>,\n    moved: Condvar,\n    window: usize,\n    provision_mode: u8,\n}\n",
    )
    once(
        c,
        "                Work::Finish(buf, dst, stored) => {\n"
        "                    if buf.finish(dst, k)? != stored {\n"
        "                        return None;\n"
        "                    }\n",
        "                Work::Finish(buf, dst, stored) => {\n"
        "                    if self.provision_mode == 1 {\n"
        "                        crate::prov128::provision_block(dst);\n"
        "                    }\n"
        "                    if buf.finish_with(dst, k, self.provision_mode == 2)? != stored {\n"
        "                        return None;\n"
        "                    }\n",
    )
    once(
        c,
        "struct Decode<'a> {\n    data: &'a [u8],\n    bits: &'a [u64],\n    levels: Vec<u32>,\n    decoders: Vec<Decoder>,\n    k: Kernels,\n}\n",
        "struct Decode<'a> {\n    data: &'a [u8],\n    bits: &'a [u64],\n    levels: Vec<u32>,\n    decoders: Vec<Decoder>,\n    k: Kernels,\n    provision_mode: u8,\n}\n",
    )
    once(
        c,
        "        Some(Decode {\n            data,\n            bits,\n            levels,\n            decoders: (0..workers).map(|_| Decoder::default()).collect(),\n            k: Kernels::detect(),\n        })\n",
        "        Some(Decode {\n            data,\n            bits,\n            levels,\n            decoders: (0..workers).map(|_| Decoder::default()).collect(),\n            k: Kernels::detect(),\n            provision_mode: 0,\n        })\n",
    )
    once(
        c,
        "        let pool = Pool {\n            state: Mutex::new(state),\n            moved: Condvar::new(),\n            window: self.decoders.len() * WINDOW_PER_WORKER,\n        };\n",
        "        let pool = Pool {\n            state: Mutex::new(state),\n            moved: Condvar::new(),\n            window: self.decoders.len() * WINDOW_PER_WORKER,\n            provision_mode: self.provision_mode,\n        };\n",
    )

    budget = src / "placed" / "contiguous" / "budget.rs"
    once(
        budget,
        "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n",
        "    let mut dst = crate::demand_zero::try_zeroed(shape.capacity)?;\n"
        "    decode.provision_mode = crate::prov128::mode_for_fresh(shape.capacity);\n",
    )


def patch_ab(ab: Path) -> None:
    once(
        ab,
        '            "mibz2-whole" => Decoder::Whole,\n',
        '            "mibz2-whole" => Decoder::Whole,\n'
        '            "direct-plain" => Decoder::DirectPlain,\n'
        '            "direct-mpw-block" => Decoder::DirectMpwBlock,\n'
        '            "direct-mpw-128k" => Decoder::DirectMpw128k,\n',
    )
    once(
        ab,
        "    Whole,\n    WholeFirsttouch,",
        "    Whole,\n    DirectPlain,\n    DirectMpwBlock,\n    DirectMpw128k,\n    WholeFirsttouch,",
    )
    arm_code = (
        "        Decoder::DirectPlain | Decoder::DirectMpwBlock | Decoder::DirectMpw128k => whole(path, h, last, |d| {\n"
        "            let mode: u8 = match arm {\n"
        "                Decoder::DirectMpwBlock => 1,\n"
        "                Decoder::DirectMpw128k => 2,\n"
        "                _ => 0,\n"
        "            };\n"
        "            mibz2::prov128::reset_counters();\n"
        "            mibz2::prov128::ARM.store(mode, std::sync::atomic::Ordering::Relaxed);\n"
        "            let before = pages_now();\n"
        "            let r = mibz2::decode_parallel(d, threads).map_err(|e| e.to_string());\n"
        "            let after = pages_now();\n"
        "            *PAGES.lock().unwrap() = Some((before, after, mode));\n"
        "            r\n"
        "        }),\n"
    )
    once(
        ab,
        "        Decoder::Whole => whole(path, h, last, |d| {\n",
        arm_code + "        Decoder::Whole => whole(path, h, last, |d| {\n",
    )
    once(
        ab,
        "fn rusage(who: i32) -> (f64, i64) {\n",
        "type Pages = (f64, f64, i64, i64);\n"
        "static PAGES: std::sync::Mutex<Option<(Pages, Pages, u8)>> = std::sync::Mutex::new(None);\n"
        "static HUGE: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);\n\n"
        "/// Read after output verification and before buffer drop: outside `api_s`, inside `wall`.\n"
        "fn huge_now() {\n"
        '    *HUGE.lock().unwrap() = std::fs::read_to_string("/proc/self/smaps_rollup").ok().and_then(|s| {\n'
        '        s.lines().find_map(|l| l.strip_prefix("AnonHugePages:")?.split_whitespace().next()?.parse::<u64>().ok())\n'
        "    });\n"
        "}\n\n"
        "/// (user s, system s, minor faults, major faults) of this process so far.\n"
        "fn pages_now() -> Pages {\n"
        "    let mut r = Rusage::default();\n"
        "    // SAFETY: a plain out-parameter of the size the kernel writes (struct rusage, LP64).\n"
        "    unsafe { getrusage(0, &mut r) };\n"
        "    let t = |tv: [i64; 2]| tv[0] as f64 + tv[1] as f64 * 1e-6;\n"
        "    (t(r.utime), t(r.stime), r.rest[4], r.rest[5])\n"
        "}\n\n"
        "/// Per-call resource deltas and provisioning telemetry.\n"
        "fn pages_json() -> String {\n"
        "    let Some((a, b, mode)) = *PAGES.lock().unwrap() else { return String::new() };\n"
        "    use std::sync::atomic::Ordering::Relaxed;\n"
        "    let w = |x: &std::sync::atomic::AtomicU64| x.load(Relaxed);\n"
        "    let huge = *HUGE.lock().unwrap();\n"
        '    let thp = std::fs::read_to_string("/sys/kernel/mm/transparent_hugepage/enabled").unwrap_or_default();\n'
        '    let thp = thp.split([\'[\', \']\']).nth(1).unwrap_or("unknown").to_string();\n'
        "    format!(\n"
        '        ",\\"call_user_s\\":{:.6},\\"call_sys_s\\":{:.6},\\"call_minflt\\":{},\\"call_majflt\\":{},\\"thp\\":\\"{thp}\\",\\"anon_huge_kib\\":{},\\"used_direct\\":{},\\"forced_workers\\":{},\\"arm_mode\\":{},\\"provision_calls\\":{},\\"provision_bytes\\":{},\\"provision_failed\\":{},\\"provision_errno\\":{}",\n'
        "        b.0 - a.0, b.1 - a.1, b.2 - a.2, b.3 - a.3,\n"
        '        huge.map_or("null".into(), |v| v.to_string()),\n'
        "        mibz2::prov128::DIRECT.load(Relaxed),\n"
        '        mibz2::prov128::forced().map_or("null".into(), |v| v.to_string()),\n'
        "        mode,\n"
        "        w(&mibz2::prov128::CALLS), w(&mibz2::prov128::BYTES), w(&mibz2::prov128::FAILED),\n"
        "        mibz2::prov128::ERRNO.load(Relaxed),\n"
        "    )\n"
        "}\n\n"
        "fn rusage(who: i32) -> (f64, i64) {\n",
    )
    once(
        ab,
        "    marks().verified = Some(Instant::now());\n    last();\n    Ok(())\n}\n\n/// An in-memory reader arm's run",
        "    marks().verified = Some(Instant::now());\n    huge_now();\n    last();\n    Ok(())\n}\n\n/// An in-memory reader arm's run",
    )
    once(
        ab,
        "    let held = held + &marks().json();\n",
        "    let held = held + &marks().json() + &pages_json();\n",
    )


def main() -> None:
    if len(sys.argv) != 3:
        sys.exit("usage: stage.py DEST PIN")
    dest, pin = Path(sys.argv[1]), sys.argv[2]
    if dest.exists():
        sys.exit(f"stage: {dest} exists")
    dest.mkdir(parents=True)
    root = subprocess.check_output(
        ["git", "-C", str(HERE), "rev-parse", "--show-toplevel"], text=True
    ).strip()
    tar = subprocess.check_output(["git", "archive", pin, *INPUTS], cwd=root)
    subprocess.run(["tar", "-x", "-C", str(dest)], input=tar, check=True)
    src = dest / "src"
    shutil.copy(HERE / "prov128.rs", src / "prov128.rs")
    patch_lib(src)
    patch_program(src)
    patch_contiguous(src)
    patch_ab(dest / "examples" / "ab.rs")
    shutil.copy(HERE / "checks.rs", dest / "examples" / "checks.rs")
    print(f"staged direct-prefault-128k-i9 from {pin} into {dest}")


if __name__ == "__main__":
    main()
