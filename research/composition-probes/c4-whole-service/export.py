"""Generate disposable crates from exactly the peeled tag. No change to a live decoder."""

import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TAG = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"


def export(dst):
    files = "Cargo.toml Cargo.lock rust-toolchain.toml README.md examples benches tests src"
    raw = subprocess.check_output(["git", "archive", TAG, *files.split()], cwd=HERE.parents[2])
    subprocess.run(["tar", "xf", "-", "-C", dst], input=raw, check=True)


def edit(dst, name, edits):
    path = dst / "src" / name
    s = path.read_text()
    for anchor, code, after, count in edits:
        if s.count(anchor) != count:
            raise ValueError((name, anchor, s.count(anchor), count))
        s = s.replace(anchor, anchor + "\n" + code if after else code + "\n" + anchor)
    path.write_text(s)


def mark(anchor, name, arg="0", after=True, count=1):
    return (anchor, f'crate::exposure::mark("{name}", ({arg}) as u64);', after, count)


def census(dst):
    src = dst / "src"
    shutil.copyfile(HERE / "census.rs", src / "open/census.rs")
    with (src / "open.rs").open("a") as f:
        f.write("\npub(crate) mod census;\n")
    edit(
        dst,
        "placed/contiguous.rs",
        [
            ("Work::Plan(i, mut buf) => {", "crate::open::census::PLACE.set(i);", True, 1),
        ],
    )
    edit(
        dst,
        "open.rs",
        [
            (
                "let Some(end) = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))",
                "census::count(&self.open, root, bits, m, n, false);",
                False,
                2,
            ),
            (
                "if out_tail_tour::Arena::can_direct_into(m, end) {",
                "census::count(&self.open, root, bits, m, end, true);",
                False,
                2,
            ),
        ],
    )


def diagnostic(dst, amplified=False):
    src = dst / "src"
    shutil.copyfile(HERE / "exposure.rs", src / "exposure.rs")
    with (src / "lib.rs").open("a") as f:
        f.write("\npub mod exposure;\n")
    edit(
        dst,
        "placed/contiguous/budget.rs",
        [
            mark("let bits = candidates(data, workers)?;", "scan", "workers", False),
            mark("let bits = candidates(data, workers)?;", "scanned", "bits.len()"),
            (
                "let mut dst = first(shape.capacity.min(limit))?;",
                'crate::exposure::mark("reserved",dst.len() as u64);\n'
                "crate::exposure::prepare(&mut dst, shape.workers);",
                True,
                1,
            ),
            mark(
                "let state = decode.epoch(carry.rebind(&mut dst[at..]))?;",
                "epoch",
                "shape.workers",
                False,
            ),
            mark(
                "let state = decode.epoch(carry.rebind(&mut dst[at..]))?;", "joined", "state.front"
            ),
            mark("dst.shrink_to_fit();", "shrink", "at"),
        ],
    )
    edit(
        dst,
        "placed/contiguous.rs",
        [
            ("struct Buffer<'f> {", "probe_id: usize,", True, 1),
            mark(
                "let (mut b, mut end, by_lane) = self.read(data, bit, until, level, k, shelf)?;",
                "read",
                "by_lane",
            ),
            mark("st.ready_finish.push_back((buf, dst, plan.crc));", "carve", "i"),
            mark("st.plans[i] = Some(plan);\n        st.front += 1;", "direct", "i"),
            mark("st = self.moved.wait(st).unwrap();", "sleep", "st.front", False),
            mark("st = self.moved.wait(st).unwrap();", "wake", "st.front"),
            mark("while let Some(job) = self.take(&mut spare) {", "enter", "0", False),
            (
                "Work::Plan(i, mut buf) => {",
                'buf.probe_id = i; crate::exposure::mark("job",i as u64);',
                True,
                1,
            ),
            mark("PlanOutcome::DirectDone => {", "done", "i"),
            mark("PlanOutcome::Pending(plan) => {", "queued", "plan.len"),
            mark("st.pending[i] = Some(buf);", "submit", "i"),
            mark("Work::Finish(mut buf, dst, stored) => {", "finish", "buf.probe_id"),
            mark("shelf.frames.dead(&mut buf.tape);", "finished", "buf.probe_id"),
            mark("        Some(())\n    }\n}\n\n/// Walk in bit order", "exit", "0", False),
        ],
    )
    edit(
        dst,
        "joined/front.rs",
        [
            mark("let Some(h) = head else {", "header", "0", False),
            mark("self.trees = l.trees;", "lane", "rows.is_some()"),
        ],
    )
    edit(
        dst,
        "open.rs",
        [
            mark("shelf.build(&mut self.open.edges);", "rank", "ranks.m", False, 2),
            mark("let cursors = if self.rle_meta.enabled {", "induce", "ns", False),
            mark(
                "kernel_hit!(RankBuilt);\n        stats.bands = self.bands.len();",
                "wire",
                "self.bands.len()",
            ),
            mark(
                "shelf.release_words(overlay_words, syms, syms_tag, &mut lent.words);",
                "wired",
                "n",
                False,
                2,
            ),
            mark(
                "let Some(end) = Program::edit::<true, _>(&mut self.open, n, m, root, bits, Some(queues))",
                "edit",
                "n",
                False,
                2,
            ),
            mark("if out_tail_tour::Arena::can_direct_into(m, end) {", "edited", "end", False, 2),
            mark("if let Some(dst) = claim_dst(end) {", "attempt", "end", False, 2),
            mark(
                "let captured = if shelf.wired(lent, tape, Program::pages(m)) {",
                "defer",
                "end",
                False,
                2,
            ),
        ],
    )
    path = src / "open/out_tail_tour.rs"
    s = path.read_text()
    start = s.index("    fn chase_pages<T: Tape>(")
    stop = s.index("        let m = links.len();", start)
    wrap = """
        crate::exposure::mark("chase",T::CODES as u64);
        let paid = if crate::exposure::extra() {
            let first = self.exposure_once(links,root,bits,stop,max_pages,out)?;
            crate::exposure::mark("again",links.len() as u64);
            Some(std::hint::black_box(first))
        } else { None };
        let result = self.exposure_once(links,root,bits,stop,max_pages,out)?;
        crate::exposure::mark("chased",links.len() as u64);
        if let Some(first) = paid { assert_eq!(first,result); }
        Some(result)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline(never)]
"""
    if amplified:
        anchor = 'crate::exposure::mark("again",links.len() as u64);'
        wrap = wrap.replace(
            anchor,
            """
            for _ in 1..4 {
                let next = self.exposure_once(links,root,bits,stop,max_pages,out)?;
                assert_eq!(first,std::hint::black_box(next));
            }
            """
            + anchor,
        )
    s = s[:stop] + wrap + s[start:stop].replace("chase_pages", "exposure_once") + s[stop:]
    assert s.count("crate::crc::update_with(") == 4
    path.write_text(s.replace("crate::crc::update_with(", "crate::exposure::crc("))
    path = src / "open/out_tail_tour/program.rs"
    s = path.read_text()
    assert s.count("crc::update_with(") == 2
    path.write_text(
        s.replace("use crate::{crc, Kernels};", "use crate::Kernels;").replace(
            "crc::update_with(", "crate::exposure::crc("
        )
    )


if __name__ == "__main__":
    out = Path(sys.argv[1])
    export(out)
    if sys.argv[2] in ("diagnostic", "dose"):
        diagnostic(out, sys.argv[2] == "dose")
    elif sys.argv[2] == "census":
        census(out)
    else:
        assert sys.argv[2] == "stock"
