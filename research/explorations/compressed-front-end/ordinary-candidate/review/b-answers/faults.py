import os, pathlib, re, shutil, subprocess, sys
W, R, L, C, O, U, P = ("runs/windows.rs", "runs/by_rows.rs", "rle/listed.rs", "open/count.rs", "open.rs", "runs.rs", "placed/contiguous.rs")
F = [
 ("none", None),
 ("48 records after a long run move on, not 64", W, ("for h in 0..4 {\n                _mm256_storeu_si256(\n                    next.add(16 * h)", "for h in 0..3 {\n                _mm256_storeu_si256(\n                    next.add(16 * h)")),
 ("a long run at a window's last literal is not seen", W, ("(*(*turn).long).at as usize) < i - W {", "(*(*turn).long).at as usize) < i - W - 1 {")),
 ("a long run at the 64th literal of those handed over is lost", W, ("if at as usize >= BATCH {\n            let at = at - BATCH as u32;", "if at as usize >= BATCH && at as usize != BATCH + 63 {\n            let at = at - BATCH as u32;")),
 ("the second batch is not emptied", W, ("        st.add(second).write_bytes(0, offset_of!(Batch, long));\n", "        let _ = second;\n")),
 ("symbols 256 left over are not noticed", W, ("if !src.pos256.is_empty()\n        || ", "if false\n        || ")),
 ("a symbol 256 that is no 255 is not noticed", W, ("if *s.add(p) != 255 || ", "if ")),
 ("the rows so far are not held to the bound after a batch", W, ("if work.rows(sum0) as usize > b.max_len {", "if work.rows(sum0) as usize > (1 << 24) + b.max_len {")),
 ("the total is not held to the bound", W, ("    if n > b.max_len {\n        return Err(TooLong);\n    }\n    r.counts", "    r.counts")),
 ("the first run's pieces beyond 127 rows are written, but one row less", W, ("(*st).x[la - 1] += open << 8;", "(*st).x[la - 1] += open.min(1 << 19) << 8;")),
 ("the front begins at 4,096 symbols fewer", W, ("!(LEAST..1 << 24)", "!(LEAST - 4096..1 << 24)")),
 ("a table kept with the marks one too high", W, ("(marks >> 8) as u8 + 1; 32]", "(marks >> 8) as u8 + 2; 32]")),
 ("the stamps begin again and the marks are not cleared", W, ("            (*st).m = [0; 256 + W + 32];\n", "")),
 ("a chunk of whole symbols read from the block only with twice the room", W, ("if left >= CHUNK + OVER {", "if left >= CHUNK + 128 {")),
 ("the fill's rows of the tile behind are kept", R, ("            let t = _mm256_load_si256(from);\n            _mm256_store_si256(from, none);", "            let t = _mm256_load_si256(from);")),
 ("the count of records for a pass by rows", R, ("const LEAST: usize = 12;", "const LEAST: usize = 120;")),
 ("short blocks filled by rows", R, ("const SHORT: usize = 4096;", "const SHORT: usize = 1;")),
 ("the first byte's rows of the middle are looked for one eight too low", R, ("        let mut before = half;\n", "        let mut before = half - 8;\n")),
 ("a window past the last whole one, run finder", L, ("let windows = ((n - 4 - i) / WINDOW).min(PART);", "let windows = ((n - 3 - i) / WINDOW).min(PART);")),
 ("as shipped, but a window past the end", L, ("while i < stop && i + WINDOW + 4 <= n {", "while i < stop && i + WINDOW + 1 <= n {")),
 ("the list has no room behind its last place", L, ("const ROOM: usize = PART * WINDOW + FEW;", "const ROOM: usize = PART * WINDOW;")),
 ("no part is ever listed", L, ("many = (runs.len() - before) * FEWEST >= windows;", "many = false && (runs.len() - before) * FEWEST >= windows;")),
 ("only the first of the three bytes behind a place is looked at", L, ("m & (m >> 1) & (m >> 2)", "m & (m >> 1) & (m >> 1)")),
 ("the count takes long runs alone to the cap", C, ("    if m > cap_m || strips > cap_strips {\n        return Some(false);", "    if m > cap_m || strips > cap_strips + 1 {\n        return Some(false);")),
 ("the count's last records left out", C, ("    for i in i..n {\n        one(", "    for i in (i + 1).min(n)..n {\n        one(")),
 ("a run of 16 rows parted by the row is a strip more", C, ("before + 1 + after > super::LIMIT", "before + 1 + after >= super::LIMIT")),
 ("a dense block that the count takes is put to the kernel without its cap", O, ("Some(cap) if within(runs, p, cap, k) => Answer::Perhaps(cap),", "Some(cap) if within(runs, p, cap, k) => Answer::Perhaps(Cap::NONE),")),
 ("blocks of the kernel's own density asked for as the denser ones are", O, ("Some(cap) if crate::cells::lazy_counts_admit(records, n) => {", "Some(cap) if records == 1 && crate::cells::lazy_counts_admit(records, n) => {")),
 ("the kernel refuses all", O, ("Some(cap) if cap.m == u32::MAX => Answer::Perhaps(cap),", "Some(cap) if cap.m == u32::MAX => if FORCED { Answer::Perhaps(cap) } else { Answer::No },")),
 ("a sum that is settled is not compared", P, ("                if crc != b.crc {\n                    return None;\n                }\n                buf.settled_crc", "                buf.settled_crc")),
 ("a row of the walk past the block is let through", P, ("        if ptr as usize >= n {\n            return None;\n        }\n        // whether", "        // whether")),
 ("a worker's buffer keeps the last block's sum", P, ("            prog.reset();\n        }\n        self.settled_crc = None;", "            prog.reset();\n        }")),
 ("the program's block is not reset", P, ("        if let Some(prog) = self.program.as_mut() {\n            prog.reset();\n        }\n        self.settled_crc = None;", "        self.settled_crc = None;")),
 ("the bytes have no room for what the walk writes past them", P, ("const PAST: usize = 16;", "const PAST: usize = 0;")),
 ("the bytes' length is not looked at", P, ("        if buf.pre.len() != n {\n            return None;\n        }\n", "")),
 ("the buffers of a worker that has none are made again", P, ("        self.state.lock().unwrap().kept[me] = Some(kept);", "        let _ = me; self.state.lock().unwrap().kept[0] = Some(kept);")),
 ("the shipped front begins where the new one stopped", U, ("            Err(_) => {}\n        }\n        front_compact_with_syms(b,", "            Err(_) => { r.trusted = true; r.len = 1; }\n        }\n        front_compact_with_syms(b,")),
 ("a block too long is called so whatever it is", U, ("windows::Left::TooLong) if !WHICH =>", "windows::Left::TooLong) =>")),
 ("a settled block's list of runs is the last block's", P, ("                buf.settled_crc = Some(crc);\n                buf.runs.clear();", "                buf.settled_crc = Some(crc);")),
 ("a changed buffer's program is not reset", P, ("            prog.reset();\n        }\n        self.settled_crc = None;", "            let _ = prog;\n        }\n        self.settled_crc = None;")),
 ("literals after the end have a row each", W, ("(&mut (*b).w)[n..BATCH].fill(0);", "(&mut (*b).w)[n..BATCH].fill(1);")),
 ("no list for an alphabet of nothing", W, (".clamp(1, 256)", ".min(256)")),
 ("the bytes' buffer is not made before the inversion", P, ("        runs::room(&mut buf.pre, n + PAST);\n        #[cfg", "        #[cfg")),
 ("the column's buffer is not made before it is read", P, ("            runs::room(&mut s.ll, bytes);\n", "")),
 ("a long run of exactly 127 rows", W, ("let more = ((rows - 1) / CAP) as usize;", "let more = (rows / CAP) as usize;")),
 ("symbols 256 of a chunk's last 32 are 255s", W, ("                if p >= n {\n", "                if p >= n - n % 2 {\n")),
 ("a run whose place is the last of a window and a part", L, ("many = (runs", "i = i.max(1); many = (runs")),
 ("the last run's end is the next part's first place", L, ("                    if at + 5 >= i {\n                        i = at + 5;", "                    if at + 5 >= i {\n                        i = at + 4 + usize::from(at % 4096 != 4095);")),
 ("first run held to 2^18", W, ("(*st).x[la - 1] += open << 8;", "(*st).x[la - 1] += open.min(1 << 18) << 8;")),
 ("first run held to 2^16", W, ("(*st).x[la - 1] += open << 8;", "(*st).x[la - 1] += open.min(1 << 16) << 8;")),
]
def main():
    tree, work = (pathlib.Path(x).resolve() for x in sys.argv[1:3]); only = set(map(int, sys.argv[3:])) or set(range(len(F)))
    copy = work / "plant"; env = {**os.environ, "CARGO_TARGET_DIR": str(work / "tp")}
    if not copy.exists(): shutil.copytree(tree, copy, ignore=shutil.ignore_patterns("target"))
    whole = os.environ.get("WHOLE")
    run = ["cargo", "test", "--offline", "-j", "3", "--config", "profile.dev.opt-level=1", "--config", "profile.dev.debug=0"] + ([] if whole else ["--lib"])
    for number, (name, file, *ch) in enumerate(F):
        if number not in only: continue
        if file:
            p = copy / "src" / file; sound = (tree / "src" / file).read_text(); s = sound
            places = [s.count(a) for a, _ in ch]
            if any(n != 1 for n in places): print(f"{number:2} {name}: NOT PLANTED {places}", flush=True); continue
            for a, b in ch: s = s.replace(a, b)
            p.write_text(s)
        b = subprocess.run(["nice", *run, "--no-run"], cwd=copy, env=env, capture_output=True, text=True)
        if b.returncode: print(f"{number:2} {name}: DOES NOT COMPILE {b.stderr[-600:]}", flush=True)
        else:
            r = subprocess.run(["nice", "timeout", "-k", "5", os.environ.get("LIMIT", "500"), *run, "--no-fail-fast", "--", *(os.environ.get("ONLY", "").split()), "--test-threads", "3"], cwd=copy, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
            ran = len(re.findall(r"^test .* \.\.\. ", r.stdout, re.M)); failed = sorted(set(re.findall(r"^test (\S+)(?: - should panic)? \.\.\. FAILED", r.stdout, re.M)))
            print(f"{number:2} {name}: {'WAITS' if r.returncode == 124 else 'killed' if 'signal:' in r.stdout else 'failed' if failed or r.returncode else 'NOT NOTICED'}: {ran} ran; {', '.join(x.replace('tests::', '') for x in failed[:6])}{' ...' if len(failed) > 6 else ''}", flush=True)
        if file: p.write_text(sound)
main()
