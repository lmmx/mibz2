#!/usr/bin/env python3
"""A copy of a decoder's tree that also counts the finished plans that wait, for ten.sh. usage: waits.py TREE COPY

Of blocks of 65,536 bytes and more: how many were planned while an earlier block was not (their plans wait), how many other plans waited when
one was published (mean and most), and how many output buffers were ever made, which is the most that were out at once. A line on stderr at the
end of each epoch. No clock: the order is that of the run it is counted in. The same edits fit the shipped tree, the join and this one."""
import pathlib
import shutil
import sys

tree, copy = map(pathlib.Path, sys.argv[1:3])
shutil.rmtree(copy, ignore_errors=True)
shutil.copytree(tree, copy, ignore=shutil.ignore_patterns("target", ".git"))
p = copy / "src/placed/contiguous.rs"
s = p.read_text()
# (under the pool's lock, all three)
EDITS = {
    "st.pending[i] = Some(buf);\n": "waits::ready(st.plans[i].map_or(0, |p| p.len), i != st.front);\n",
    "st.front += 1;\n": "waits::gone(plan.len);\n",
    "        if st.failed {\n            return None;\n        }\n": "        waits::say(st.free.len());\n",
}
for old, new in EDITS.items():
    assert s.count(old) == 1, (s.count(old), old)
    s = s.replace(old, old + new)
s += '''
mod waits {
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
    static HERE: AtomicUsize = AtomicUsize::new(0);
    static MOST: AtomicUsize = AtomicUsize::new(0);
    static SUM: AtomicUsize = AtomicUsize::new(0);
    static ALL: AtomicUsize = AtomicUsize::new(0);
    static LATE: AtomicUsize = AtomicUsize::new(0);

    pub(super) fn ready(len: usize, waits: bool) {
        if len >= 65_536 {
            ALL.fetch_add(1, Relaxed);
            LATE.fetch_add(usize::from(waits), Relaxed);
            let n = HERE.fetch_add(1, Relaxed);
            SUM.fetch_add(n, Relaxed);
            MOST.fetch_max(n + 1, Relaxed);
        }
    }

    pub(super) fn gone(len: usize) {
        if len >= 65_536 {
            HERE.fetch_sub(1, Relaxed);
        }
    }

    pub(super) fn say(made: usize) {
        let [all, late, sum, most] = [&ALL, &LATE, &SUM, &MOST].map(|x| x.load(Relaxed));
        eprintln!("waits: plans {all} waited {late} others {:.2} most {most} buffers {made}", sum as f64 / all.max(1) as f64);
    }
}
'''
p.write_text(s)
