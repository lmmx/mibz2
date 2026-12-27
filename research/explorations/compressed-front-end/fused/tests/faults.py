#!/usr/bin/env python3
"""Faults planted one at a time in a copy of a tree of this directory's `make.py`; the unit tests must fail, or wait for ever, for each.

usage: faults.py TREE WORK [NUMBER..]    (number 0: none is planted, and all tests must pass)

A fault is a name, a file under src, and one or more (old, new). Two that were tried change no answer and no test sees them: the solo lane's goal compared with a
run's end, and a bad block that looks ended to the front, which `made_beside` asks about again."""
import os
import pathlib
import re
import shutil
import subprocess
import sys

POOL, FRONT, HEAD, LANES, LOOP, DENSE, FUSED, TURNS, TOP = ("placed/contiguous.rs", "joined/front.rs", "joined/head.rs", "joined/lanes.rs", "joined/lanes.s", "joined/dense.rs",
                                                            "joined/fused.rs", "joined/fused.s", "joined.rs")
WAIT, TELL = "while lane.end.is_none() && lane.written() < n {", "None => self.len = lane.written(),"
FAULTS = [
    ("none", None),
    # the header, and the runs behind the symbols
    ("57 bits of 56 in the lengths", HEAD, ("r.skip((two + 1).min(56))", "r.skip(two + 1)")),
    ("the list one record nearer to the symbols", HEAD, ("groups * GROUP + SLACK + 8 + 7", "groups * GROUP + SLACK + 7")),
    ("the list left where it was written", HEAD, ("list.copy_within(..=runs, groups - runs);\n    let list = at + (groups - runs) * 8;", "let list = at;")),
    ("a header's claim believed", HEAD, ("groups = groups.min(most.div_ceil(GROUP as u64) as usize).max(1);", "let _ = most;")),
    ("a group too few for the bits left", HEAD, ("most.div_ceil(GROUP as u64)", "(most / GROUP as u64)")),
    ("the header's own bits counted as symbols", HEAD, ("let most = until.saturating_sub(end)", "let most = until.saturating_sub(bit.min(end))")),
    ("room before the header is read through", HEAD, ("let end = unsafe { sound(r, tables, sels, alpha) }?;", "let end = unsafe { sound(r, tables, sels, alpha) }.unwrap_or(bit);")),
    ("the old buffer kept while a larger one is asked for", HEAD, ("*out = Vec::new(); // (given back before a larger one is asked for)\n            out.reserve_exact(room(groups));",
                                                                  "let more = Vec::with_capacity(room(groups) * 2);\n            *out = more;")),
    ("selectors past the groups kept", HEAD, ("if i >= most {", "if i > most {")),
    ("a selector too many looked at, read through", HEAD, ("for _ in left..zeros.count_ones() as usize {", "for _ in left + 1..zeros.count_ones() as usize {")),
    ("no check of the header's end", HEAD, ("(r.bit() <= d.len() as u64 * 8).then_some(Head {", "(r.bit() < u64::MAX).then_some(Head {")),
    # the lane
    ("a refill from 18 bits on", LOOP, ("cmp     ebp, 64 + 17 ", "cmp     ebp, 64 + 18 ")),
    ("the guard's exit taken for the other", LANES, ("l.meet(why == GUARD);", "l.meet(why != GUARD);")),
    ("a cell too few", "joined/layout.rs", ("const CELLS: usize = 2294;", "const CELLS: usize = 2293;")),
    ("no check of the input's end", FRONT, ("if bit <= job.data.len() as u64 * 8", "if bit <= u64::MAX.max(job.bit)")),
    ("a limit too high", FRONT, ("max_len: h.max_len,", "max_len: h.max_len + 1,")),
    ("no admission", FRONT, ("if !ranks::admits(b, k) {", "if ranks::admits(b, k) != ranks::admits(b, k) {")),
    # the pool
    ("the first block's level for all", POOL, ("until, levels[i], &mut buf", "until, levels[0], &mut buf")),
    ("the lane asked for all 256 bytes", POOL, ("if joined::all_bytes(data, bit) {", "if joined::all_bytes(data, bit) && level > 9 {")),
    ("the header's bytes a bit off", TOP, ("bit.saturating_add(48 + 32 + 25)", "bit.saturating_add(48 + 32 + 24)")),
    ("the block's own bit for the next one's", POOL, ("bits.get(i + 1).copied()", "bits.get(i).copied()")),
    ("the shipped reader's for the dense front", POOL, ("Some((b, br.bit_pos(), false))", "Some((b, br.bit_pos(), until > bit))")),
    ("two readers' tables: the lane's kept", POOL, ("        self.joined = None;\n", "")),
    ("two readers' tables: the shipped one's kept", POOL, ("                self.scan = None;\n", "")),
    ("new tables for a tiny block", POOL, ("self.scan.is_some() && until.saturating_sub(bit) < joined::FULL", "self.scan.is_some() && until < bit")),
    ("a small buffer for the shipped reader", POOL, ("if self.syms.bytes.capacity() < MAX_SYMS {", "if self.syms.bytes.capacity() < 1 {")),
    ("tables made late by the calling thread", POOL, ("        decoders[0].joined = Front::new(k).map(Box::new);\n", "")),
    # the front beside the lane
    ("the front asks for a batch and not for what is read past it", DENSE, ("len = feed.upto(at + BATCH + OVER)?;", "len = feed.upto(at + BATCH)?;")),
    ("the lane alone stops too early, and that looks like the end", FUSED, (WAIT, WAIT.replace("< n", "+ 1000 < n"))),
    ("symbols are read that are not written yet", FUSED, (WAIT, WAIT.replace("< n", "+ 1000 < n")), (TELL, "None => self.len = lane.written().max(n.min(1 << 20)),")),
    ("a lookup's exit counts a literal too many", TURNS, ("RARE    2, 2, \\p", "RARE    2, 3, \\p")),
    ("an exit counts a literal too few", TURNS, ("RARER   7, 9, \\p", "RARER   7, 8, \\p")),
    ("the last exit counts a literal too many", TURNS, ("RARER   11, 14, \\p", "RARER   11, 15, \\p")),
    ("a literal has its neighbour's width", TURNS, ("LITERAL 9, -44,", "LITERAL 9, -40,")),
    ("a full chunk is not seen", TURNS, ("    test    eax, 768\n    jnz     \\name\\()_on", "    test    eax, 256\n    jnz     \\name\\()_on")),
    ("a byte that leaves the slots leaves its cursor", TURNS, ("    mov     dword ptr [rsi + 4*r12 + \\by], eax\n", "")),
    ("deep ranks from 64 on move the tail wrongly", TURNS, ("    vpblendvb ymm5, ymm5, ymmword ptr [rsi + \\tail + 32], ymm3\n", "")),
    ("a chunk that a deep literal fills has the cursor after it", TURNS, ("    sub     eax, ebp\n    mov     dword ptr [rsi + 4*rdx], eax\n", "")),
    ("a front handed over for any block", FRONT, ("Some(m) if m.of == Of::new(b, r, out) => {", "Some(m) => {")),
    ("what the shipped front refuses is not asked at the end", DENSE, ("self.takes(&b, literals).then_some(())", "Some(())")),
    ("every full block is begun", FRONT, ("&& perhaps(&h, l.most)", "")),
    ("a block near the next candidate is begun", FRONT, ("job.until.saturating_sub(job.bit) >= FULL", "true")),
    ("the lane does not move by a turn", FUSED, ("            lane.r = t.lane;\n            // SAFETY: both", "            // SAFETY: both")),
    ("room one byte short", DENSE, ("self.need(max_len, out.is_empty()) <= out.len()", "self.need(max_len, out.is_empty()) <= out.len() + 1")),
    ("strips that grow to twice their size", DENSE, (".reserve_exact(3 * (max_len", ".reserve(3 * (max_len")),
    # what the two checkers of the loop planted and the tests of then did not notice
    ("a panic below the assembly is not stopped", DENSE, ("        std::process::abort();\n", "")),
    # (one byte less changes nothing for a buffer that begins at an even address, as every allocator here gives)
    ("two bytes less behind the symbols", HEAD, ("groups * GROUP + SLACK + 8 + 7", "groups * GROUP + SLACK + 8 + 5")),
    ("the guard reckons with 16 bits a symbol", LOOP, ("    lea     rax, [\\inp + rbx*4]", "    lea     rax, [\\inp + rbx*2]")),
    ("one chunk too many handed out", DENSE, ("if s.chunks == s.in_out {", "if s.chunks > s.in_out {")),
    ("a block that ran out of chunks is not refused", DENSE, ("if (*st).failed || many", "if many")),
    ("a block that runs out of chunks is not marked", DENSE, ("        s.failed = true;\n        s.slots[k] = (c", "        s.slots[k] = (c")),
    ("the mark of a block that ran out of chunks stays for the next", DENSE, ("    s.failed = false;\n", "")),
    ("a literal past 95 with one rank too many for its chunk", DENSE, ("+ w < STRIDE {\n            fits =", "+ w <= STRIDE {\n            fits =")),
    ("the record of a made front is not cleared when a block is read", FRONT, ("        self.made = None;\n        let trees", "        let trees")),
    ("a made front is for any `Ranks`", FRONT, ("            ranks: std::ptr::from_ref(r) as usize,", "            ranks: std::ptr::from_ref(r) as usize & 0,")),
    ("a made front is for any buffer of queues", FRONT, ("            queues: of(out),", "            queues: (0, out.len() & 0),")),
    ("only blocks of the first level are made beside the lane", DENSE, ("            || b.max_len > MAX_ROWS\n            || b.most", "            || b.max_len > 100_000\n            || b.most")),
    ("the pool gives `read` another buffer than it asks `front` with", POOL, ("                    queues: &mut self.scratch.rle,", "                    queues: &mut self.scratch.ll,")),
    ("ranks of 32 to 63 are not counted", TURNS, ("    adc     dword ptr [rsi + \\deep], 0\n", "")),
    ("ranks of 32 to 63 are counted from the block's start", DENSE, ("let deep = ((*st).deep - deep0) as usize;", "let deep = ((*st).deep) as usize;")),
    ("the lane alone does not look at its guard", LOOP, ("    ja      \\name\\()_guard\n", "")),
    ("a block of all 256 byte values is made beside the lane", DENSE, ("if !(3..=256).contains(&b.eob)", "if !(3..=257).contains(&b.eob)")),
    # (its text is made from the tree's own: `long_code`)
    ("no refill after a long code in lookup 11 of a turn", TURNS),
]


def long_code(tree):
    """A second ODD with a later limit, which lookup 11 of a turn takes"""
    loop, turns = ((tree / "src" / f).read_text() for f in (LOOP, TURNS))
    odd = loop[loop.index(".macro ODD buf"):]
    odd = odd[:odd.index(".endm") + 6].replace(".macro ODD", ".macro ODDX").replace("cmp     ebp, 64 + 17", "cmp     ebp, 64 + 20")
    call = next(x for x in turns.splitlines(True) if x.startswith("    ODD ") and "\\k" in x)
    rare, purge = "# Its rare ways. They return behind it", '".purgem FUSED",'
    return [(rare, odd + rare), (call, ".if \\k == 11\n" + call.replace("ODD ", "ODDX ") + ".else\n" + call + ".endif\n"), (purge, purge + ' ".purgem ODDX",', FUSED)]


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
        sound, places = {}, []
        for old, new, *other in changes or (long_code(tree) if file else []):
            p = copy / "src" / (other[0] if other else file)
            s = p.read_text()
            sound.setdefault(p, s)
            places.append(s.count(old))
            p.write_text(s.replace(old, new))
        if any(n != 1 for n in places):
            print(f"{number:2} {name}: NOT PLANTED, places {places}", flush=True)
            bad += 1
            for p, s in sound.items():
                p.write_text(s)
            continue
        # (built first, so that the limit is on the tests alone)
        b = subprocess.run(["nice", *run, "--no-run"], cwd=copy, env=env, capture_output=True, text=True)
        r = b if b.returncode else subprocess.run(["nice", "timeout", "-k", "5", "240", *run, "--", "joined::", "pool_tests::", "--test-threads", "2"], cwd=copy, env=env,
                                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        ran = re.findall(r"^test \S+::(\w+) \.\.\.", r.stdout, re.M)
        failed = sorted(set(re.findall(r"^test \S+::(\w+) \.\.\. FAILED", r.stdout, re.M)))
        killed = "signal:" in r.stdout
        caught = r.returncode == 124 or failed or killed
        ok = r.returncode == 0 if not file else bool(caught) and not b.returncode
        bad += not ok
        said = "does not compile " + b.stderr[-400:] if b.returncode else "waits for ever" if r.returncode == 124 else f"killed; failed: {', '.join(failed)}" if killed else f"{len(ran)} ran, failed: {', '.join(failed) or 'none'}"
        print(f"{number:2} {name}: {'as wanted' if ok else 'NOT CAUGHT' if file else 'NOT AS WANTED'}: {said}", flush=True)
        for p, s in sound.items():
            p.write_text(s)
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
