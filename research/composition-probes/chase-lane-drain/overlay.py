#!/usr/bin/env python3
"""Copy the crate at REV and set the chase's segment supply N and quantum Q, with counters.
usage: overlay.py DEST REV N Q [close]
  close: price a cheaper segment end (vector sentinel search, no 64-bit divide, whole-quantum copy)"""
import pathlib, subprocess, sys
dest, rev, n, q = pathlib.Path(sys.argv[1]), sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
here = pathlib.Path(__file__).resolve().parent
repo = here.parents[2]
dest.mkdir(parents=True)
ar = subprocess.Popen(['git', 'archive', rev], cwd=repo, stdout=subprocess.PIPE)
subprocess.run(['tar', '-x', '-C', str(dest)], stdin=ar.stdout, check=True)
assert ar.wait() == 0

def sub(path, a, b, count=1):
    p = dest / path
    t = p.read_text()
    if t.count(a) < 1:
        raise SystemExit(f'{path}: anchor missing: {a}')
    p.write_text(t.replace(a, b, count))

T = 'src/open/out_tail_tour.rs'
P = 'src/open/out_tail_tour/program.rs'
sub(T, 'const N: usize = 96;', f'const N: usize = {n};')
if q != 32:
    assert q == 16
    sub(T, 'const QUANTUM: usize = 32;', 'const QUANTUM: usize = 16;')
    t = (dest / T).read_text()
    old = '(&mut out[base..base + 64]).try_into().unwrap(),'
    assert t.count(old) == 2
    t = t.replace(old, '(&mut out[base..base + 32]).try_into().unwrap(),')
    t = t.replace('write_u16_quantum32_fast(\n', 'write_u16_quantum16(\n')
    t += '''
#[inline(always)]
fn write_u16_quantum16(dst: &mut [u8; 32], src: &[u16; 16]) {
    for (d, s) in dst.chunks_exact_mut(2).zip(src) {
        d.copy_from_slice(&s.to_le_bytes());
    }
}
'''
    (dest / T).write_text(t)
# lane-steps: one count a quantum of the twelve-lane kernel
sub(T, '''        while complete < N {
            #[cfg(all(target_arch = "x86_64", not(miri)))]
            core::arch::asm!''', '''        while complete < N {
            quanta += 1;
            #[cfg(all(target_arch = "x86_64", not(miri)))]
            core::arch::asm!''')
t = (dest / T).read_text()
i = t.index('unsafe fn run_out_u16_const_bits')
j = t.index('let mut num_pages = 0usize;', i)
t = t[:j] + 'let mut quanta = 0u64;\n        ' + t[j:]
k = t.index('let path = trace_cycle(&follower)?;', j)
t = t[:k] + 'crate::drain::add(crate::drain::STEPS, quanta * (L * QUANTUM) as u64);\n        crate::drain::add(crate::drain::VISITS, m as u64);\n        ' + t[k:]
(dest / T).write_text(t)
sub(P, 'self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;',
    '''let t0 = crate::drain::now();
        self.record(&mut o.edges[..m], root, bits, stop, n, pages, scratch)?;
        crate::drain::add(crate::drain::RECORD, crate::drain::now() - t0);''')
sub(P, '        self.emit(scratch, dst, kernels)', '''        let t0 = crate::drain::now();
        let r = self.emit(scratch, dst, kernels);
        crate::drain::add(crate::drain::EMIT, crate::drain::now() - t0);
        r''')
with open(dest / 'src/lib.rs', 'a') as f:
    f.write('''
/// Research counters (overlay only).
#[doc(hidden)]
pub mod drain {
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    pub const STEPS: usize = 0;
    pub const VISITS: usize = 1;
    pub const RECORD: usize = 2;
    pub const EMIT: usize = 3;
    pub static SERIES: std::sync::Mutex<[Vec<u64>; 2]> = std::sync::Mutex::new([Vec::new(), Vec::new()]);
    pub static C: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
    pub fn add(i: usize, v: u64) {
        C[i].fetch_add(v, Relaxed);
        if i >= RECORD { SERIES.lock().unwrap()[i - RECORD].push(v); }
    }
    pub fn take() -> [u64; 4] { std::array::from_fn(|i| C[i].swap(0, Relaxed)) }
    pub fn now() -> u64 { unsafe { core::arch::x86_64::_rdtsc() } }
    pub fn direct(data: &[u8], workers: usize) -> Option<Vec<u8>> {
        crate::placed::contiguous::budget::attempt_budget(data, workers, crate::placed::contiguous::MAX_OUTPUT).map(|x| x.0)
    }
}
''')
if 'close' in sys.argv[5:]:
    t = (dest / T).read_text()
    i = t.index('unsafe fn run_out_u16_const_bits')
    h, b = t[:i], t[i:]
    def one(a, c):
        global b
        assert a in b, a
        b = b.replace(a, c, 1)
    one("""batch[lane]
                        .iter()
                        .position(|&x| x == stop as u16)
                        .unwrap_or(QUANTUM)""", 'drain_find(&batch[lane], stop as u16)')
    j = b.index('if len == QUANTUM {'); k = b.index('} else {', j); e = b.index('}', k + 8)
    b = b[:j] + b[j + len('if len == QUANTUM {'):k] + b[e + 1:]
    one('let offset = (x + m - root as usize) % m;', 'let y = x + m - root as usize;\n                    let offset = if y >= m { y - m } else { y };')
    one('let id = (offset * N).div_ceil(m);', 'let id = (offset as f64 * per_row + 0.5) as usize;')
    one('let mut follower = [N; N];', 'let per_row = N as f64 / m as f64;\n        let mut follower = [N; N];')
    b += """
/// First index holding `stop`, or QUANTUM.
#[inline(always)]
fn drain_find(x: &[u16; QUANTUM], stop: u16) -> usize {
    use core::arch::x86_64::*;
    // SAFETY: SSE2 is baseline on x86-64 and every load is inside `x`.
    unsafe {
        let s = _mm_set1_epi16(stop as i16);
        let p = x.as_ptr() as *const __m128i;
        let mut hits = 0u64;
        for i in 0..QUANTUM / 16 {
            let a = _mm_cmpeq_epi16(_mm_loadu_si128(p.add(2 * i)), s);
            let c = _mm_cmpeq_epi16(_mm_loadu_si128(p.add(2 * i + 1)), s);
            hits |= (_mm_movemask_epi8(_mm_packs_epi16(a, c)) as u32 as u64) << (16 * i);
        }
        (hits | 1 << QUANTUM).trailing_zeros() as usize
    }
}
"""
    (dest / T).write_text(h + b)
(dest / 'examples/drain.rs').write_text((here / 'drain.rs').read_text())
