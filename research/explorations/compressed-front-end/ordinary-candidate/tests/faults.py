#!/usr/bin/env python3
"""Faults planted one at a time in a copy of a tree of this directory's `make.py`; the unit tests must fail, or wait for ever, for each.

usage: faults.py TREE WORK [NUMBER..]    (number 0: none is planted, and all tests must pass)

A fault is a name, a file under src, and one or more (old, new). The first ones in the windows' front are those of `../windows/mutants.py`."""
import os
import pathlib
import re
import shutil
import subprocess
import sys

WINDOWS, ROWS, COUNT, LISTED, OPEN, RUNS, PLAN = ("runs/windows.rs", "runs/by_rows.rs", "open/count.rs", "rle/listed.rs", "open.rs", "runs.rs", "placed/contiguous.rs")
TESTS = ["windows::tests::", "by_rows::tests::", "count::tests::", "listed::tests::", "asked_tests::", "worker_tests::", "pool_tests::", "refused_tests::", "feeder_tests::", "closed_pages::", "made_blocks::"]
FAULTS = [
    ("none", None),
    # the front: its kernel
    ('one class of ranks up to 224 bytes', WINDOWS, ('if la <= 192 {', 'if la <= 224 {')),
    ('rank 62 in the wrong class, first batch', WINDOWS, ('_mm256_cmpgt_epi8(_mm256_set1_epi8(-64), x)', '_mm256_cmpgt_epi8(_mm256_set1_epi8(-66), x)')),
    ('ranks 62 and 63 in the wrong class, woven', WINDOWS, ('static FIRST: Lanes = Lanes([0xC0C0_C0C0; 8]);', 'static FIRST: Lanes = Lanes([0xBEBE_BEBE; 8]);')),
    ('a move inside an eight left out, first batch', WINDOWS, ('        step!(8 * i + 6, 7);\n', '')),
    ('a move inside an eight left out, woven', WINDOWS, ('first_row!($n, $r, "6", "7"), ', '"", ')),
    ('a move of an eight over another left out, woven', WINDOWS, ('row1!("6"),\n                row1!("7")', 'row1!("6"),\n                ""')),
    ("a row with another's scale, woven", WINDOWS, ('row2!("5", "ymm13"),\n                row2!("6", concat!', 'row2!("5", "ymm12"),\n                row2!("6", concat!')),
    ('pairs of eights in the wrong order', WINDOWS, ('for u in (0..i).rev() {\n            p[n]', 'for u in 0..i {\n            p[n]')),
    ('rows over 127 not counted', WINDOWS, ('            self.over[usize::from(r[i] >> 8)] += rows - CAP;\n', '')),
    ('no ninth bit for a place of rank 62, first window', WINDOWS, ('_mm256_subs_epu8(_mm256_set1_epi8(64), _mm256_or_si256(r, z))', '_mm256_subs_epu8(_mm256_set1_epi8(62), _mm256_or_si256(r, z))')),
    ('no ninth bit for a place of rank 63, the others', WINDOWS, ('vpaddb ymm1, ymm4, ymmword ptr [{code} + ', 'vpaddb ymm1, ymm5, ymmword ptr [{code} + ')),
    ('marks not cleared in time', WINDOWS, ('self.stamp + LANES as u32 > 255', 'self.stamp + LANES as u32 > 287')),
    ("the list's odd 32 not closed up", WINDOWS, ('"jz 6f",', '"jmp 6f",')),
    ('the pack begins too late, one class', WINDOWS, ('"and {moves:e}, 0xC0\\n"', '"and {moves:e}, 0xC0\\nadd {moves:e}, 32\\n"')),
    ('the pack begins too late, two classes', WINDOWS, ('"and {moves:e}, 0x1C0\\n"', '"and {moves:e}, 0x1C0\\nadd {moves:e}, 32\\n"')),
    ('the first new entries read after the pack', WINDOWS, ('fresh!("0", "ymm5", "0")', 'fresh!("0", "ymmword ptr [{code}]", "0")')),
    ("a long run at a batch's first literal lost", WINDOWS, ('if at as usize >= BATCH {', 'if at as usize > BATCH {')),
    ('no stop at a long run', WINDOWS, ('            "jb 7f",\n            concat!("cmp {i}', '            concat!("cmp {i}')),
    ('a run of seven symbols not long', WINDOWS, ('longs += usize::from(k > 6);', 'longs += usize::from(k > 7);')),
    ("symbols after the block's end", WINDOWS, ('e[left..].fill(2);', 'e[left..].fill(0);')),
    ('symbol 256 taken for 255', WINDOWS, ('(*b).s[self.place(b, p / 32) + k as usize] = 0;', '(*b).s[self.place(b, p / 32) + k as usize] = 255;')),
    ("symbol 256's places in any order", WINDOWS, (' || rest.first().is_some_and(|&q| q as usize <= src.at + p)', '')),
    ('a long run at the last literal', WINDOWS, ('if ((*(*turn).long).at as usize) < end {', 'if ((*(*turn).long).at as usize) < end - W + 1 {')),
    ('symbols past the list not noticed', WINDOWS, ('_mm256_set1_epi8(la.min(255) as u8 as i8)', '_mm256_set1_epi8(-1)')),
    ('the first run left out of the list', WINDOWS, ('(*st).x[la - 1] += open << 8;', '(*st).x[la - 1] += (open - 1) << 8;')),
    ("a window's widths in the order of the literals", WINDOWS, ('s[k % 16 / 4][k / 16 * 16', 's[k % 16 / 4 ^ 1][k / 16 * 16')),
    ("the structure's first pass a step short", WINDOWS, ('            first!("96", "12"),\n', '')),
    ("the pack's length without a sign", WINDOWS, ('"jl 5f",', '"jb 5f",'), ('"jge 4b",', '"jae 4b",')),
    ('symbols read past their end', WINDOWS, ('if left >= CHUNK + OVER {', 'if left >= CHUNK + 64 {')),
    ("a chunk's masks past their array", WINDOWS, ('let turns = n.div_ceil(64) * 2;', 'let turns = n.div_ceil(64) * 2 + 2;')),
    ('records past their buffer', WINDOWS, ('room_for_records(m, b.max_len));', 'room_for_records(m, b.max_len) - 162);')),
    # and its place and its memory
    ("the state a page past its room", WINDOWS, ("(p as usize + room).checked_sub(size_of::<State>())?", "(p as usize + room + 4096).checked_sub(size_of::<State>())?")),
    ("the state over the last symbols", WINDOWS, ("    if at < m {\n", "    if at + 4096 < m {\n")),
    ("a state that is not of zeros", WINDOWS, ("        st.write_bytes(0, offset_of!(State, batch) + offset_of!(Batch, long));\n", "")),
    ("zeros over the lists of long runs, whose pages are not wanted", WINDOWS, ("        st.write_bytes(0, offset_of!(State, batch) + offset_of!(Batch, long));\n", "        st.write_bytes(0, size_of::<State>());\n")),
    ("a block too small for it", WINDOWS, ("!(LEAST..1 << 24).contains(&m)", "!(1..1 << 24).contains(&m)")),
    ("a bound that its entries cannot count", WINDOWS, (" || b.max_len > LONGEST {", " {")),
    ("a refused block's records are the last one's", WINDOWS, ("    (r.trusted, r.len, r.injective) = (false, 0, false);\n    r.runs.clear();\n", "")),
    # the bounds that keep the records in their buffer
    ("a first run longer than the block is written", WINDOWS, ("    if open as usize > b.max_len {\n        return Err(TooLong);\n    }\n", "")),
    ("long runs' rows are not held to the bound", WINDOWS, ("        if self.big > self.max_len {\n            return Err(TooLong);\n        }\n", "")),
    ("the first run's rows are not among the long ones'", WINDOWS, ("big: open as usize,", "big: 0,")),
    ("a first run of more than 2^19 rows cut", WINDOWS, ("(*st).x[la - 1] += open << 8;", "(*st).x[la - 1] += open.min(1 << 19) << 8;")),
    ("a run of any number of digits", WINDOWS, ("            if k > DIGITS {\n                return Err(TooLong);\n            }\n", "")),
    ("a block left for another reason is called too long", WINDOWS, ("pub(super) enum Left {", "#[allow(dead_code)]\npub(super) enum Left {"), ("use Left::{TooLong, Undecided};", "use Left::{TooLong, TooLong as Undecided};")),
    ("a run longer than a long run may be is left undecided", WINDOWS, ("            if k > DIGITS {\n                return Err(TooLong);", "            if k > DIGITS {\n                return Err(Undecided);")),
    ("every byte of an alphabet called different", WINDOWS, ("r.injective = super::seq_is_injective(&b.seq_to_unseq, b.eob);", "r.injective = true;")),
    ("a row more than the block may have", WINDOWS, ("seq: &b.seq_to_unseq,\n        max_len: b.max_len,\n", "seq: &b.seq_to_unseq,\n        max_len: b.max_len + 1,\n")),
    # the table
    ("room for six rows past the table", ROWS, ("tt.reserve(n as usize + 8);", "tt.reserve(n as usize + 6);")),
    ("the second half's first carry a row off", ROWS, ("before += 31 - set", "before += 30 - set")),
    ("the first half's carry for the next pass", ROWS, ("        carry = carry2;\n", "")),
    ("eight of the rows left over not moved", ROWS, ("for k in 0..STEP / 8 {", "for k in 0..STEP / 8 - 1 {")),
    ("blocks of rows that an entry has no room for", ROWS, ("const MOST: usize = 1 << 20;", "const MOST: usize = 1 << 23;")),
    ("the tile not emptied behind a pass", ROWS, ("            _mm256_store_si256(at, none);\n            let y", "            let y")),
    # the count
    ("the pieces of a run that was cut counted", COUNT, ("_mm256_srai_epi16::<8>(_mm256_cmpeq_epi8(x, b))", "_mm256_srai_epi16::<8>(_mm256_and_si256(zero, b))")),
    ("a total on its cap taken for one below", COUNT, ("(m < cap_m && strips < cap_strips)", "(m <= cap_m && strips <= cap_strips)")),
    ("a thin run a row longer", COUNT, ("_mm256_set1_epi16(LIMIT)", "_mm256_set1_epi16(LIMIT + 1)")),
    ("a vector past the records' end", COUNT, (".min(n - 15)", ".min(n - 14)")),
    ("a part too long for its lanes", COUNT, ("const PART: usize = 1024;", "const PART: usize = 8192;")),
    ("a run that the primary row parts is one strip", COUNT, ("strips as usize + usize::from(parted)", "strips as usize + usize::from(parted && false)")),
    # the runs
    ("a window one place further", LISTED, ("const WINDOW: usize = 62;", "const WINDOW: usize = 63;")),
    ("room for one run less", LISTED, ("if runs.capacity() - before < k {", "if runs.capacity() - before + 1 < k {")),
    ("a place inside a run kept", LISTED, ("let run = from >= free;", "let run = from + 1 >= free;")),
    ("a place inside a run kept, run by run", LISTED, ("if from >= free {", "if from + 1 >= free {")),
    ("a place just after a run dropped", LISTED, ("let run = from >= free;", "let run = from > free;")),
    ("a run of four bytes", LISTED, ("free = if run { from + 5 }", "free = if run { from + 4 }")),
    ("the last listed run's end forgotten by the scan behind", LISTED, ("            i = i.max(free as usize);\n", "")),
    ("the last listed run's end forgotten by the scalar loop", LISTED, ("    i.max(free as usize)\n}", "    i\n}")),
    ("room for every place of a part", LISTED, ("            if runs.capacity() - before < k {\n", "            runs.reserve(k);\n            if runs.capacity() - before < k {\n")),
    ("no room for what the last window's stores write past its places", LISTED, ("const ROOM: usize = PART * WINDOW + FEW;", "const ROOM: usize = PART * WINDOW;"), ("const _: () = assert!((PART - 1) * WINDOW + (WINDOW - 1) / FEW * FEW + FEW <= ROOM);\n", "")),
    # the answer handed on, and the worker
    ("a refused block's queues get no room", OPEN, ("                    out.reserve((a.n + INLINE).saturating_sub(out.len()));\n", "")),
    ("a refused block gets room for the queues of its program", OPEN, ("let cap = self.within(a, None)?;", "let cap = self.within(a, Some(&mut *work))?;")),
    ("a refused block's strips get no room", OPEN, ("while edges.len() < 3 * strips {", "while false && edges.len() < 3 * strips {")),
    ("a refused block's strips get room to the exact one", OPEN, ("grow_strips(edges, edges.len() / 3 * 3, DENSE_STRIPS);", "edges.resize(3 * strips, 0);")),
    ("a refused block's strips past the cap get room too", OPEN, ("count::strips(r.records(), p) }.min(cap.strips)", "count::strips(r.records(), p) }")),
    ("a stop in the first pass is not handed on", OPEN, ("            a.answer = Answer::Stops(0);\n", "")),
    ("records of two symbols for one byte are counted", OPEN, ("if k.avx2 && r.is_injective() {", "if k.avx2 {")),
    ("a block that a count refuses is put to the kernel", OPEN, ("counted(r, cap, k) == Some(false)", "counted(r, cap, k) == None")),
    ("the question is put for another row", PLAN, ("OpenCells::ask(&s.runs, n, ptr, k)", "OpenCells::ask(&s.runs, n, ptr ^ 1, k)")),
    ("the records' bitmaps asked for with twice the room", RUNS, ("room(&mut f.lit, words);", "room(&mut f.lit, 2 * words);")),
    ("the shipped front's records asked for with twice the room", RUNS, ("room(&mut f.runs, m + slack + 2);", "f.runs.reserve(2 * (m + slack + 2));")),
    ("records asked for with twice the room", RUNS, ("        v.reserve_exact(n);", "        v.reserve(2 * n);")),
    ("a buffer that is too small kept beside the next", RUNS, ("        *v = Vec::new();\n        v.reserve_exact(n);", "        *v = Vec::with_capacity(n);")),
    ("a block too long read by a second front", RUNS, ("                if let Some(e) = too_long(&b.syms.bytes, b.max_len) {", "                if let Some(e) = too_long(&b.syms.bytes, b.max_len).filter(|_| false) {")),
    ("a run of too many symbols in a block too long is not seen", RUNS, ("                return Some(ErrorKind::RunTooLong);", "                return Some(ErrorKind::BlockTooLong);")),
    ("a block too long by its last literal is not seen", RUNS, ("        n += run + 1;\n        if n > max_len {", "        n += run + 1;\n        if n > max_len + 1 {")),
    ("every block's table filled by rows", RUNS, ("if by_rows::takes(runs.len(), n) {", "if true {")),
    # the pool's buffers
    ("a block that the open kernel gives up is given up", PLAN, ("if !s.inverse.invert_asked(&asked, &mut buf.pre, k) {", "if true || !s.inverse.invert_asked(&asked, &mut buf.pre, k) {")),
    ("each worker keeps its own", PLAN, ("    if have < need {\n        let larger", "    if false && have < need {\n        let larger")),
    ("a buffer changed for one of any size", PLAN, ("have + 1..=need + need / 32", "have + 1..=usize::MAX")),
    ("a buffer changed for the least that is larger", PLAN, ("best.max_by_key(", "best.min_by_key(")),
    ("a table made after another block was refused", PLAN, ("        if st.failed {\n            return None;\n        }\n        let rest", "        let rest")),
    ("a block begun after another was refused", PLAN, ("        if st.failed {\n            return None;\n        }\n        st.kept[me].take()", "        st.kept[me].take()")),
    ("what a worker's buffers lie in made by the worker", PLAN, ("resize_with(workers, || Some(Box::default()));", "resize_with(workers, || None);"), ("        st.kept[me].take()\n", "        st.kept[me].take().or_else(|| Some(Box::default()))\n")),
    ("a buffer changed with its list and its program", PLAN, ("            pool.fit_bytes(&mut buf.pre, n + PAST);\n", "            change(buf, pool.state.lock().unwrap().free.iter_mut(), |b| b.pre.capacity(), n + PAST);\n            let _ = Pool::fit_bytes;\n")),
    ("a walk keeps what its long segments took", "bwt.rs", ("            if b.capacity() > self.room {", "            if false && b.capacity() > self.room {")),
    ("a segment's room is doubled", "bwt.rs", ("        b.reserve_exact(b.capacity() / 4);", "        b.reserve(b.capacity());")),
    ("a table asked for with twice the room", "bwt.rs", ("        crate::runs::room(&mut self.tt.0, n + 8);", "        self.tt.0.clear();\n        self.tt.0.reserve(n + 8);")),
    ("a refused block's worker keeps its buffers from the pool", PLAN, ("        pool.give(me, kept);\n        let len = len?;", "        let len = len?;\n        pool.give(me, kept);")),
    # the plain workers and the parallel reader
    ("a block behind a refused one is begun", "parallel.rs", (" || shared.behind_a_refused(place) {\n            continue;", " {\n            continue;")),
    ("a block behind a refused one is inverted", "parallel.rs", ("                if shared.behind_a_refused(place) {\n                    return None;\n                }\n", "")),
    ("nobody is told of a refused block", "parallel.rs", ("            shared.refused.fetch_min(place, Ordering::AcqRel);\n", "")),
    ("every block is left once one is refused", "parallel.rs", ("self.refused.load(Ordering::Acquire) < place", "self.refused.load(Ordering::Acquire) != u64::MAX && place < u64::MAX")),
    ("a chunk asked for before its first byte is there", "read.rs", ("                    let mut first = [0];\n", "                    let mut first = [0];\n                    let early = vec![0u8; CHUNK];\n"), ("                    let mut buf = d.spare();\n", "                    drop(early);\n                    let mut buf = d.spare();\n")),
    ("an input's last chunk keeps the room of a whole one", "read.rs", ("                        buf = Vec::from(&buf[..]);\n", "")),
    ("a chunk without its first byte", "read.rs", ("                    buf[0] = first[0];\n", "")),
    ("a longer input's last chunk is copied beside the others", "read.rs", ("if n < CHUNK && alone {", "if n < CHUNK {")),
    ("an input's last chunk is cut where it lies", "read.rs", ("                        buf = Vec::from(&buf[..]);\n", "                        buf.shrink_to_fit();\n")),
    ("no buffer of symbols is kept", "parallel.rs", ("            st.free_syms.push(syms);\n        }\n        None\n", "            return Some(syms);\n        }\n        None\n")),
    ("the buffers of symbols are kept when the scanner ends", "parallel.rs", ("        let unwanted = std::mem::take(&mut st.free_syms);\n", "        let unwanted = ();\n")),
    ("a worker keeps its symbols' buffer once the scanner has ended", "parallel.rs", ("        if st.end.is_some() || st.free_syms.len()", "        if st.free_syms.len()")),
]


def main():
    tree, work = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
    only, copy, bad = set(map(int, sys.argv[3:])) or set(range(len(FAULTS))), work / "tree", 0
    env = {**os.environ, "CARGO_TARGET_DIR": str(work / "build")}
    shutil.rmtree(copy, ignore_errors=True)
    shutil.copytree(tree, copy, ignore=shutil.ignore_patterns("target"))
    run = ["cargo", "test", "--offline", "-j", "2", "--config", "profile.dev.opt-level=1", "--config", "profile.dev.debug=0", "--lib"]
    for number, (name, file, *changes) in enumerate(FAULTS):
        if number not in only:
            continue
        if file:
            p = copy / "src" / file
            sound = s = p.read_text()
            places = [s.count(old) for old, _ in changes]
            if any(n != 1 for n in places):
                print(f"{number:2} {name}: NOT PLANTED, places {places}", flush=True)
                bad += 1
                continue
            for old, new in changes:
                s = s.replace(old, new)
            p.write_text(s)
        # (built first, so that the limit is on the tests alone)
        b = subprocess.run(["nice", *run, "--no-run"], cwd=copy, env=env, capture_output=True, text=True)
        r = b if b.returncode else subprocess.run(["nice", "timeout", "-k", "5", "240", *run, "--", *TESTS, "--test-threads", "2"], cwd=copy, env=env,
                                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        ran = re.findall(r"^test \S+::(\w+) \.\.\.", r.stdout, re.M)
        failed = sorted(set(re.findall(r"^test \S+::(\w+) \.\.\. FAILED", r.stdout, re.M)))
        killed = "signal:" in r.stdout
        caught = r.returncode == 124 or failed or killed
        ok = r.returncode == 0 if not file else bool(caught) and not b.returncode
        bad += not ok
        said = "does not compile " + b.stderr[-400:] if b.returncode else "waits for ever" if r.returncode == 124 else f"killed; failed: {', '.join(failed)}" if killed else f"{len(ran)} ran, failed: {', '.join(failed) or 'none'}"
        print(f"{number:2} {name}: {'as wanted' if ok else 'NOT CAUGHT' if file else 'NOT AS WANTED'}: {said}", flush=True)
        if file:
            p.write_text(sound)
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
