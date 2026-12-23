//! Standalone Linux diagnostic for `#3466`'s `mremap` EFAULT failure,
//! `GLIBC_TUNABLES=glibc.malloc.hugetlb=1`, PMD survival across `mremap`,
//! and economical two-step fallible `try_reserve_exact` growth.
//!
//! This binary is an isolated research diagnostic only; it is never linked
//! into `mibz2` production code.

use std::alloc::{alloc, dealloc, Layout};
use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::time::Instant;

const MADV_HUGEPAGE: i32 = 14;
const MADV_NOHUGEPAGE: i32 = 15;
const HUGE_PAGE: usize = 2 << 20;
const BASE_PAGE: usize = 4096;

#[repr(C)]
#[derive(Default)]
struct Rusage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14], // [0]=maxrss, [4]=minflt, [5]=majflt
}

extern "C" {
    fn madvise(addr: *mut c_void, len: usize, advice: i32) -> i32;
    fn getrusage(who: i32, usage: *mut Rusage) -> i32;
}

#[derive(Clone, Copy)]
struct Stats {
    user_s: f64,
    sys_s: f64,
    minflt: i64,
    majflt: i64,
    maxrss_kib: i64,
    vm_hwm_kib: u64,
    vm_peak_kib: u64,
    anon_huge_kib: u64,
}

fn read_proc_kib(path: &str, key: &str) -> u64 {
    let Ok(s) = std::fs::read_to_string(path) else {
        return 0;
    };
    for line in s.lines() {
        if let Some(rest) = line.strip_prefix(key) {
            if let Some(tok) = rest.split_whitespace().next() {
                if let Ok(v) = tok.parse::<u64>() {
                    return v;
                }
            }
        }
    }
    0
}

fn sample_stats() -> Stats {
    let mut r = Rusage::default();
    // SAFETY: plain out-parameter matching Linux LP64 struct rusage.
    unsafe { getrusage(0, &mut r) };
    let tv = |t: [i64; 2]| t[0] as f64 + t[1] as f64 * 1e-6;
    Stats {
        user_s: tv(r.utime),
        sys_s: tv(r.stime),
        minflt: r.rest[4],
        majflt: r.rest[5],
        maxrss_kib: r.rest[0],
        vm_hwm_kib: read_proc_kib("/proc/self/status", "VmHWM:"),
        vm_peak_kib: read_proc_kib("/proc/self/status", "VmPeak:"),
        anon_huge_kib: read_proc_kib("/proc/self/smaps_rollup", "AnonHugePages:"),
    }
}

fn advise_interior_2m(spare: &mut [MaybeUninit<u8>], advice: i32) -> (usize, i32) {
    let p = spare.as_mut_ptr();
    let skip = p.align_offset(HUGE_PAGE);
    let len = spare.len().saturating_sub(skip) & !(HUGE_PAGE - 1);
    if len == 0 {
        return (0, 0);
    }
    // SAFETY: p.add(skip)..p.add(skip + len) lies strictly inside spare's
    // exclusively owned writable capacity; advice is MADV_HUGEPAGE or
    // MADV_NOHUGEPAGE, neither of which discards or unmaps data.
    let rc = unsafe { madvise(p.add(skip).cast(), len, advice) };
    (len, rc)
}

fn touch_write(spare: &mut [MaybeUninit<u8>], fill_len: usize, seed: u8) {
    let dst = &mut spare[..fill_len];
    // Write 64 KiB stripes to exercise full page faulting and memory bandwidth.
    for (i, chunk) in dst.chunks_mut(64 << 10).enumerate() {
        let val = seed.wrapping_add(i as u8);
        // SAFETY: MaybeUninit<u8> has the same layout as u8; write_bytes initializes it.
        unsafe {
            std::ptr::write_bytes(chunk.as_mut_ptr() as *mut u8, val, chunk.len());
        }
    }
}

fn fold_bytes(buf: &[u8]) -> u64 {
    let mut acc = 0u64;
    for chunk in buf.chunks_exact(8) {
        acc = acc.wrapping_add(u64::from_le_bytes(chunk.try_into().unwrap()));
    }
    for &b in buf.chunks_exact(8).remainder() {
        acc = acc.wrapping_add(b as u64);
    }
    acc
}

fn count_vmas_for_range(start: usize, end: usize) -> (usize, Vec<String>) {
    let Ok(maps) = std::fs::read_to_string("/proc/self/maps") else {
        return (0, Vec::new());
    };
    let mut matched = Vec::new();
    for line in maps.lines() {
        let Some(range) = line.split_whitespace().next() else {
            continue;
        };
        let Some((a, b)) = range.split_once('-') else {
            continue;
        };
        let Ok(va) = usize::from_str_radix(a, 16) else {
            continue;
        };
        let Ok(vb) = usize::from_str_radix(b, 16) else {
            continue;
        };
        if vb > start && va < end {
            matched.push(format!("{va:x}-{vb:x} ({} KiB)", (vb - va) / 1024));
        }
    }
    (matched.len(), matched)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("ordinary");
    // Exact Wikidata x4 output geometry: compressed = 47,419,732 B (4 * 11,854,933),
    // first epoch = 4 * compressed = 189,678,928 B, target = 838,800,784 B.
    let first: usize = args
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(189_678_928);
    let target: usize = args
        .get(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(838_800_784);

    let s0 = sample_stats();
    let t0 = Instant::now();

    if mode == "aligned_2m_alloc" {
        // Control: check whether a 2 MiB-aligned single allocation keeps full AnonHugePages.
        let layout = Layout::from_size_align(target, HUGE_PAGE).unwrap();
        // SAFETY: non-zero size, valid power-of-two alignment.
        let ptr = unsafe { alloc(layout) };
        assert!(!ptr.is_null());
        let len_aligned = target & !(HUGE_PAGE - 1);
        // SAFETY: ptr..ptr+len_aligned is our exclusive 2 MiB-aligned allocation.
        unsafe {
            madvise(ptr.cast(), len_aligned, MADV_HUGEPAGE);
            std::ptr::write_bytes(ptr, 0x5a, target);
        }
        let t_api = t0.elapsed().as_secs_f64();
        let slice = unsafe { std::slice::from_raw_parts(ptr, target) };
        let fold = fold_bytes(slice);
        let t_all = t0.elapsed().as_secs_f64();
        let s1 = sample_stats();
        let (vma_n, _) = count_vmas_for_range(ptr as usize, ptr as usize + target);
        println!(
            "{{\"mode\":\"{mode}\",\"api_s\":{t_api:.6},\"all_s\":{t_all:.6},\"user_s\":{:.6},\"sys_s\":{:.6},\"minflt\":{},\"majflt\":{},\"vm_hwm_kib\":{},\"vm_peak_kib\":{},\"anon_huge_kib\":{},\"vmas_covering_buf\":{},\"fold\":{fold}}}",
            s1.user_s - s0.user_s,
            s1.sys_s - s0.sys_s,
            s1.minflt - s0.minflt,
            s1.majflt - s0.majflt,
            s1.vm_hwm_kib,
            s1.vm_peak_kib,
            s1.anon_huge_kib,
            vma_n
        );
        // SAFETY: matches alloc(layout).
        unsafe { dealloc(ptr, layout) };
        return;
    }

    let mut out: Vec<u8> = Vec::new();
    let mut epochs: Vec<String> = Vec::new();
    let mut epoch = 0usize;

    while out.len() < target {
        let cap = out.capacity();
        if cap == 0 {
            match mode {
                "single_reserve_interior" => {
                    // Upfront 1.1 GiB reservation that covers target (839 MiB).
                    let want = 1_138_073_600usize;
                    if out.try_reserve_exact(want).is_err() {
                        out.reserve(first);
                    }
                }
                "single_reserve_underestimate" => {
                    // Upfront reservation that underestimates target (500 MiB < 839 MiB),
                    // triggering one growth realloc after interior MADV_HUGEPAGE.
                    let want = 500 << 20;
                    if out.try_reserve_exact(want).is_err() {
                        out.reserve(first);
                    }
                }
                _ => {
                    out.reserve(first);
                }
            }
        } else {
            if mode == "interior_then_nohugepage" {
                // Test whether MADV_NOHUGEPAGE heals the split VMA before reserve.
                let base = out.as_mut_ptr();
                let skip = base.align_offset(HUGE_PAGE);
                let len = cap.saturating_sub(skip) & !(HUGE_PAGE - 1);
                if len > 0 {
                    // SAFETY: strictly inside out's allocation; MADV_NOHUGEPAGE preserves data.
                    unsafe {
                        madvise(base.add(skip).cast(), len, MADV_NOHUGEPAGE);
                    }
                }
            }
            if mode == "econ_two_step" {
                // Simulates online ratio estimation after epoch 1: reserve exact target + 5%
                // fallibly, falling back to ordinary doubling on TryReserveError.
                let est = target + (target / 20);
                let add = est.saturating_sub(out.len());
                if out.try_reserve_exact(add).is_err() {
                    out.reserve(cap);
                }
            } else {
                out.reserve(cap);
            }
        }

        let cur_len = out.len();
        let spare = out.spare_capacity_mut();
        if matches!(
            mode,
            "interior_madvise"
                | "interior_then_nohugepage"
                | "single_reserve_interior"
                | "single_reserve_underestimate"
        ) {
            let _ = advise_interior_2m(spare, MADV_HUGEPAGE);
        }

        let need = target - cur_len;
        let write_n = spare.len().min(need);
        touch_write(
            spare,
            write_n,
            (epoch as u8).wrapping_mul(17).wrapping_add(1),
        );
        let new_len = cur_len + write_n;
        // SAFETY: touch_write initialized every byte of spare[..write_n].
        unsafe { out.set_len(new_len) };

        let st = sample_stats();
        let ptr = out.as_ptr() as usize;
        let (vma_n, _) = count_vmas_for_range(ptr, ptr + out.capacity());
        epochs.push(format!(
            "{{\"epoch\":{epoch},\"ptr\":\"0x{ptr:x}\",\"mod2m\":{},\"len\":{},\"cap\":{},\"minflt\":{},\"anon_huge_kib\":{},\"vmas\":{vma_n}}}",
            ptr & (HUGE_PAGE - 1),
            out.len(),
            out.capacity(),
            st.minflt - s0.minflt,
            st.anon_huge_kib
        ));
        epoch += 1;
    }

    let ptr_before_shrink = out.as_ptr() as usize;
    out.shrink_to_fit();
    let t_api = t0.elapsed().as_secs_f64();
    let fold = fold_bytes(&out);
    let t_all = t0.elapsed().as_secs_f64();
    let s1 = sample_stats();
    let ptr_after = out.as_ptr() as usize;
    let (vma_n, vma_list) = count_vmas_for_range(ptr_after, ptr_after + out.capacity());
    let _ = (ptr_before_shrink, BASE_PAGE);

    println!(
        "{{\"mode\":\"{mode}\",\"api_s\":{t_api:.6},\"all_s\":{t_all:.6},\"user_s\":{:.6},\"sys_s\":{:.6},\"minflt\":{},\"majflt\":{},\"maxrss_kib\":{},\"vm_hwm_kib\":{},\"vm_peak_kib\":{},\"anon_huge_kib\":{},\"final_ptr\":\"0x{ptr_after:x}\",\"final_mod2m\":{},\"vmas_covering_buf\":{},\"vmas\":{:?},\"epochs\":[{}],\"fold\":{fold}}}",
        s1.user_s - s0.user_s,
        s1.sys_s - s0.sys_s,
        s1.minflt - s0.minflt,
        s1.majflt - s0.majflt,
        s1.maxrss_kib,
        s1.vm_hwm_kib,
        s1.vm_peak_kib,
        s1.anon_huge_kib,
        ptr_after & (HUGE_PAGE - 1),
        vma_n,
        vma_list,
        epochs.join(",")
    );
}
