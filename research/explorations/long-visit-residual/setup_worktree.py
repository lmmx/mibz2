#!/usr/bin/env python3
"""Create a scratch worktree of origin/master with research-only hooks (no change to the repository's src/):
  * lib.rs: kernel_bench_capture_prog (captures every Open block's Program, as bench/kernel_bench/dumps.py does)
  * lib.rs: lv_spell_page, a doc(hidden) wrapper around the production spell_program_page
  * examples/lv_probe.rs: copied in from this directory
  * examples/lv_pmu.rs: the registered i9 PMU probe (pmu-i9/), when present
usage: setup_worktree.py WORKTREE_DIR [REV] [--archive]
  --archive extracts REV with `git archive` instead of `git worktree add`: no .git metadata is
  written, which is what a workstation recipe wants (it must leave its checkout untouched)."""
import subprocess, sys, pathlib, re
args = [a for a in sys.argv[1:] if a != '--archive']; archive = '--archive' in sys.argv[1:]
wt = pathlib.Path(args[0]); rev = args[1] if len(args) > 1 else 'origin/master'
here = pathlib.Path(__file__).resolve().parent; repo = here.parents[2]
dumps = (repo / 'bench/kernel_bench/dumps.py').read_text()
prog_hook = re.search(r'_PROG_HOOK = """(.*?)"""', dumps, re.S).group(1)
if archive:
    wt.mkdir(parents=True)
    ar = subprocess.Popen(['git', 'archive', rev], cwd=repo, stdout=subprocess.PIPE)
    subprocess.run(['tar', '-x', '-C', str(wt)], stdin=ar.stdout, check=True)
    assert ar.wait() == 0
else:
    subprocess.run(['git', 'worktree', 'add', '-q', '--detach', str(wt), rev], cwd=repo, check=True)
lib = wt / 'src/lib.rs'
lib.write_text(lib.read_text() + '''
#[doc(hidden)]
pub fn kernel_bench_capture_prog(data: &[u8]) -> Vec<u8> {
    placed::contiguous::budget::attempt_budget(data, 4, placed::contiguous::MAX_OUTPUT).expect("contiguous route").0
}
#[doc(hidden)]
pub fn lv_crc_update(sum: u32, data: &[u8]) -> u32 { crc::update_with(sum, data, Kernels::detect()) }
''')
prog = wt / 'src/open/out_tail_tour/program.rs'
t = prog.read_text(); a = "fn emit(&self, scratch: &[u8], dst: &mut [u8], k: Kernels) -> Option<u32> {"
assert a in t; prog.write_text(t.replace(a, a + prog_hook, 1))
(wt / 'examples').mkdir(exist_ok=True)
(wt / 'examples/lv_probe.rs').write_text((here / 'lv_probe.rs').read_text())
(wt / 'examples/lv_capture.rs').write_text((here / 'lv_capture.rs').read_text())
if (here / 'pmu-i9/lv_pmu.rs').exists(): (wt / 'examples/lv_pmu.rs').write_text((here / 'pmu-i9/lv_pmu.rs').read_text())
def sub(p, a, b):
    t = p.read_text()
    if a not in t: raise SystemExit('anchor missing: ' + a)
    p.write_text(t.replace(a, b, 1))
sub(lib, 'mod open;', '#[doc(hidden)]\npub mod open;')
sub(wt / 'src/open/out_tail_tour.rs', 'pub(super) fn spell_program_page(', 'pub fn spell_program_page(')
sub(wt / 'src/open/out_tail_tour.rs', 'pub(crate) mod program;', 'pub mod program;')
with open(wt / 'src/open/out_tail_tour/program.rs', 'a') as f:
    f.write('''
// ---- research hooks (long-visit-residual); worktree only, never in src/ ----
#[doc(hidden)]
pub struct LvProg(Program);
#[doc(hidden)]
/// Research hook (throwaway copy only). Precondition kept by every caller: real captured codes, `widths` and
/// `slots` as captured or edited only so each LONG slot's range stays inside `long`, `len` the output size.
pub fn lv_build(segments: Vec<(u16, u16, u16)>, next_page: Vec<u16>, slots: Vec<[u8; INLINE]>, widths: Vec<u8>, long: Vec<u8>, len: usize) -> LvProg {
    let mut p = Program::default();
    p.segments = segments; p.arena.next_page = next_page; p.slots = slots; p.widths = widths; p.long = long; p.len = len;
    LvProg(p)
}
/// production Program::finish (spell + 32 KiB-tile CRC); dst.len() must equal len
#[doc(hidden)]
pub fn lv_finish(p: &LvProg, scratch: &[u8], dst: &mut [u8]) -> Option<u32> { p.0.finish(scratch, dst, Kernels::detect()) }
/// Program::emit with a switch for the CRC; dst may be longer than len
#[doc(hidden)]
pub fn lv_emit(p: &LvProg, scratch: &[u8], dst: &mut [u8], with_crc: bool) -> Option<usize> {
    let k = Kernels::detect();
    let s = &p.0;
    let (mut d, mut at, mut sum) = (0usize, 0usize, !0u32);
    for &(first, last, count) in &s.segments {
        let mut pg = first;
        loop {
            let words = if pg == last { count as usize } else { PAGE_CODES };
            let start = page_start(scratch.len(), pg, U16_PAGE_BYTES);
            let raw = scratch.get(start..start + words * 2)?;
            #[cfg(feature = "spell-inline-long")]
            { d += super::spell_program_page(raw, dst.get_mut(d..)?, &s.slots, &s.widths, &s.long, k.avx2)?; }
            #[cfg(not(feature = "spell-inline-long"))]
            { d += s.spell(raw, dst.get_mut(d..)?)?; }
            if with_crc && d - at >= TILE { sum = crc::update_with(sum, &dst[at..d], k); at = d; }
            if pg == last { break; }
            pg = s.arena.next_page[usize::from(pg)];
        }
    }
    if with_crc { sum = crc::update_with(sum, &dst[at..d], k); std::hint::black_box(sum); }
    Some(d)
}
''')
print('ready', wt)
