"""NX2 probe (research only): the stage_nx synthetic Huffman-shaped chain hosted in the capture
phase's 8-lane pointer chase (`run_out_u16_v2_fast`, a latency/MLP-bound loop) instead of the
spell loop. Arms: S (standalone, after the chase), I (threaded through the chase: a fixed number
of 4-lookup batches each QUANTUM x LANES chase round, remainder after). Timer slot 3 ("host")
is thread-CPU around `chase_pages`.

Usage: python3 -B stage_nx2.py ORACLE_TREE DEST
"""
import importlib.util, shutil, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("nx", HERE / "stage_nx.py")
nx = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nx)

NSYMS = r'''
    thread_local! {
        static NSYMS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    pub fn set_nsyms(n: usize) { NSYMS.with(|c| c.set(n)); }
    pub fn nsyms() -> usize { NSYMS.with(|c| c.get()) }
'''

PATCHES = [
    ("src/lib.rs", "    pub fn start_recording() {", nx.SYN.replace(
        "        if arm.contains('I') { f = 2; }",
        "        if arm.contains('I') { f = 2; }\n        if arm.contains('J') { f = 3; }") + NSYMS
        + "    pub fn start_recording() {"),
    ("src/lib.rs", 'pub const NAMES: [&str; 3] = ["candidates", "huff", "front"];',
     'pub const NAMES: [&str; 4] = ["candidates", "huff", "front", "host"];'),
    ("src/lib.rs", "pub static CPU: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];",
     "pub static CPU: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];"),
    ("src/lib.rs", "pub static COUNT: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];",
     "pub static COUNT: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];"),
    ("src/placed/contiguous.rs", "        let ptr = b.orig_ptr;\n",
     "        let ptr = b.orig_ptr;\n        crate::jr::set_nsyms(b.syms.bytes.len());\n"),
    ("src/open/out_tail_tour/program.rs",
     "        let (path, _, head, tail, used) = self\n            .arena\n            .chase_pages(links, root, bits, stop, end, max_pages, scratch)?;",
     """        let _sp = crate::jr::start(3);
        let chased = self
            .arena
            .chase_pages(links, root, bits, stop, end, max_pages, scratch);
        if crate::jr::nx_mode() == 1 {
            let mut syn = crate::jr::Syn::new();
            for _ in 0..crate::jr::nsyms() * 100 / 208 / 4 {
                syn.batch();
            }
            syn.done();
        }
        _sp.stop();
        let (path, _, head, tail, used) = chased?;"""),
    ("src/open/out_tail_tour.rs",
     "        let mut num_pages = 0usize;\n\n        while complete < N {\n            #[allow(clippy::needless_range_loop)]\n            for step in 0..QUANTUM {\n                for lane in 0..LANES {\n                    let x = state[lane];\n                    batch[lane][step] = (x >> bits) as u16;\n                    let idx = (x & mask) as usize;\n                    debug_assert!(idx < m);\n                    state[lane] = *links_ptr.add(idx);\n                }\n            }\n",
     """        let mut num_pages = 0usize;
        let nx_on = crate::jr::nx_mode() == 2;
        let nx_fine = crate::jr::nx_mode() == 3;
        let mut syn = crate::jr::Syn::new();
        let mut left = if nx_on || nx_fine { crate::jr::nsyms() * 100 / 208 / 4 } else { 0 };
        // J: batches per chase step (8 lane loads) in 16.16 fixed point
        let ratio = if nx_fine { ((left as u64) << 16) / ((m / LANES).max(1) as u64) } else { 0 };
        let mut acc = 0u64;
        let rounds = (m / (QUANTUM * LANES)).max(1);
        let per = (left + rounds / 2) / rounds;

        while complete < N {
            if nx_on && left >= per {
                left -= per;
                for _ in 0..per {
                    syn.batch();
                }
            }
            #[allow(clippy::needless_range_loop)]
            for step in 0..QUANTUM {
                for lane in 0..LANES {
                    let x = state[lane];
                    batch[lane][step] = (x >> bits) as u16;
                    let idx = (x & mask) as usize;
                    debug_assert!(idx < m);
                    state[lane] = *links_ptr.add(idx);
                }
                if nx_fine {
                    acc += ratio;
                    if acc >= 1 << 16 && left > 0 {
                        acc -= 1 << 16;
                        left -= 1;
                        syn.batch();
                    }
                }
            }
"""),
    ("src/open/out_tail_tour.rs",
     "        if taken != m {\n            return None;\n        }\n        let path = trace_cycle(&follower)?;\n        Some((path, num_pages))",
     "        for _ in 0..left {\n            syn.batch();\n        }\n        syn.done();\n        if taken != m {\n            return None;\n        }\n        let path = trace_cycle(&follower)?;\n        Some((path, num_pages))"),
]


def main():
    src, dest = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    if dest.exists():
        shutil.rmtree(dest)
    shutil.copytree(src, dest)
    for rel, old, new in PATCHES:
        p = dest / rel
        t = p.read_text()
        if t.count(old) != 1:
            raise SystemExit(f"{rel}: expected 1 match, found {t.count(old)}: {old[:60]!r}")
        p.write_text(t.replace(old, new, 1))
    d = dest / "examples/jr.rs"
    t = d.read_text()
    t = t.replace("    let blocks = mibz2::jr::freeze(&arm);",
                  "    let blocks = mibz2::jr::freeze(&arm);\n    mibz2::jr::nx_set(&arm);")
    d.write_text(t)
    print(f"staged at {dest}")


if __name__ == "__main__":
    main()
