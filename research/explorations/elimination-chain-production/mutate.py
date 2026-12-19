"""Hand mutants of eliminate_narrow, its check and the construction asserts.
cargo-mutants skips unsafe fns, so each mutant is a textual replacement that must occur
exactly once; the narrow_tests module must fail (or time out) for the mutant to be caught.

    python3 mutate.py COPY_OF_THE_CHECKOUT [MUTANT NAME...]   (MUT_DEBUG=1: a debug build)

It edits the copy's src/open/endpoint/out_scratch_flat.rs in place and restores it."""
import subprocess, sys, pathlib, os, time
root = pathlib.Path(sys.argv[1])
f = root / "src/open/endpoint/out_scratch_flat.rs"
orig = f.read_text()
M = [
 ("empty step not refused", "if w.wrapping_sub(1) >= left {", "if w > left {"),
 ("steps count", "                break;\n            }\n            left -= w;\n            taken += 1;", "                break;\n            }\n            left -= w;\n            taken += 2;"),
 ("dispatch skipped", "if L::STRIDE == Narrow::STRIDE && L::BOTTOM == Narrow::BOTTOM {\n            debug_assert!", "if false {\n            debug_assert!"),
 ("node at both tails ignored", "if x == y {\n                unsafe {", "if x == y && false {\n                unsafe {"),
 ("both-tails unlink side 0", "a.set_next(px, 0, 0);\n                    a.set_next(py, 1, 0);", "a.set_next(py, 1, 0);"),
 ("both-tails unlink side 1", "a.set_next(px, 0, 0);\n                    a.set_next(py, 1, 0);", "a.set_next(px, 0, 0);"),
 ("both-tails reload", "(x, y) = (px, py);\n                    (aw, bw) = (a.width(x), a.width(y));", "(x, y) = (px, py);\n                    (aw, bw) = (a.width(y), a.width(x));"),
 ("empty x word", "let word = if wx == 0 {\n                wy", "let word = if wx == 0 {\n                wx"),
 ("empty y word", "} else if wy == 0 {\n                wx", "} else if wy == 0 {\n                wy"),
 ("inline bound m", "if m <= INLINE && n <= INLINE && end <= limit {", "if m <= INLINE + 1 && n <= INLINE && end <= limit {"),
 ("inline bound n", "if m <= INLINE && n <= INLINE && end <= limit {", "if m <= INLINE && n <= INLINE + 1 && end <= limit {"),
 ("inline tape bound", "if m <= INLINE && n <= INLINE && end <= limit {", "if m <= INLINE && n <= INLINE && end <= limit + 16 {"),
 ("inline second copy offset", "write_unaligned(v.add(p + m) as", "write_unaligned(v.add(p + n) as"),
 ("inline copies swapped", "read_unaligned(v.add(pa) as", "read_unaligned(v.add(pb) as"),
 ("inline stop", "                    stop = end;\n", "                    stop = end + 1;\n"),
 ("inline word length", "(((m + n) as u32) << 19) | (p as u32)", "(((m + n - 1) as u32) << 19) | (p as u32)"),
 ("cold failure dropped", "(stop, failed) = (s, f);", "stop = s;\n                    let _ = f;"),
 ("cold stop dropped", "(stop, failed) = (s, f);", "failed = f;\n                    let _ = s;"),
 ("narrower branch on equal", "            if aw < bw {\n", "            if aw <= bw {\n"),
 ("side 0 pop", "let px = a.prev(x, 0);\n                    a.set_next(px, 0, 0);\n                    let ny", "let px = a.prev(x, 0);\n                    let ny"),
 ("side 0 insert next", "a.set_next(x, 0, ny);\n                    a.set_next(y, 0, x);", "a.set_next(y, 0, x);"),
 ("side 0 back link", "if ny != 0 {\n                        a.set_prev(ny, 0, x);", "if ny != 0 && false {\n                        a.set_prev(ny, 0, x);"),
 ("side 0 width writeback", "a.set_width(x, aw);\n                    a.set_word(x, word);\n                    bw -= aw;", "a.set_word(x, word);\n                    bw -= aw;"),
 ("side 0 word", "a.set_width(x, aw);\n                    a.set_word(x, word);\n                    bw -= aw;", "a.set_width(x, aw);\n                    a.set_word(x, wx);\n                    bw -= aw;"),
 ("side 0 width", "bw -= aw;", "bw -= aw - 1;"),
 ("side 0 tail stays", "if ny == 0 {\n                        // `x` went back", "if ny != 0 {\n                        // `x` went back"),
 ("side 0 register word", "// `x` went back to the tail of side 0\n                        wx = word;", "// `x` went back to the tail of side 0\n                        wx = wy;"),
 ("side 0 reload", "x = px;\n                        (aw, wx) = (a.width(x), a.word(x));\n                    }\n                }\n            } else if", "x = px;\n                        wx = a.word(x);\n                    }\n                }\n            } else if"),
 ("side 1 pop", "let py = a.prev(y, 1);\n                    a.set_next(py, 1, 0);\n                    let nx", "let py = a.prev(y, 1);\n                    let nx"),
 ("side 1 insert next", "a.set_next(y, 1, nx);\n                    a.set_next(x, 1, y);", "a.set_next(x, 1, y);"),
 ("side 1 width writeback", "a.set_width(y, bw);\n                    a.set_word(y, word);", "a.set_word(y, word);"),
 ("side 1 width", "aw -= bw;", "aw -= bw - 1;"),
 ("side 1 register word", "if nx == 0 {\n                        wy = word;", "if nx == 0 {\n                        wy = wx;"),
 ("side 1 reload", "y = py;\n                        (bw, wy) = (a.width(y), a.word(y));", "y = py;\n                        wy = a.word(y);"),
 ("equal pop", "let px = a.prev(x, 0);\n                    a.set_next(px, 0, 0);\n                    let (py0", "let px = a.prev(x, 0);\n                    let (py0"),
 ("equal link from prev", "a.set_next(py0, 0, x);", "a.set_next(py0, 0, 0);"),
 ("equal back link", "if ny0 != 0 {\n                        a.set_prev(ny0, 0, x);", "if ny0 != 0 && false {\n                        a.set_prev(ny0, 0, x);"),
 ("equal side 1 pop", "a.set_next(py1, 1, 0);", "a.set_next(py1, 1, py1);"),
 ("equal tail stays", "if ny0 == 0 {\n                        wx = word;", "if ny0 == 0 {\n                        wx = wy;"),
 ("equal new y", "y = py1;", "y = py0;"),
 ("exit side 0 tail", "a.set_prev(0, 0, x);\n            a.set_prev(0, 1, y);", "a.set_prev(0, 1, y);"),
 ("exit side 1 tail", "a.set_prev(0, 0, x);\n            a.set_prev(0, 1, y);", "a.set_prev(0, 0, x);"),
 ("exit x width", "if x != 0 {\n                a.set_width(x, aw);", "if x == 0 {\n                a.set_width(x, aw);"),
 ("exit y width", "if y != 0 {\n                a.set_width(y, bw);", "if y == 0 {\n                a.set_width(y, bw);"),
 ("no panic", "if left != 0 && !failed {\n            step_out_of_range();", "if false {\n            step_out_of_range();"),
 ("tape failure lost", "(self.tape.stop, self.tape.failed) = (stop, failed);", "self.tape.stop = stop;"),
 ("rows lost", "(*remaining, *steps) = (left, taken);\n    }\n}\n\n/// The `Narrow` arena", "*steps = taken;\n    }\n}\n\n/// The `Narrow` arena"),
 ("half swapped", "(self.0.add(id as usize * 4 + side) as *mut u16).add(high)", "(self.0.add(id as usize * 4 + side) as *mut u16).add(1 - high)"),
 ("sound: stop", "|| self.tape.stop > limit\n", "\n"),
 ("sound: word lane", "let low_mask = [0xFFFF, 0xFFFF, 0, FLAT_MASK as i32];", "let low_mask = [0xFFFF, 0xFFFF, 0, 0];"),
 ("sound: side 1 high", "let high_bound = [last, last, MAX, MAX];", "let high_bound = [last, MAX, MAX, MAX];"),
 ("sound: side 0 low", "let low_bound = [last, last, MAX, limit];", "let low_bound = [MAX, last, MAX, limit];"),
 ("sound: off by one", "let (last, limit) = (nodes as i32 - 1, limit as i32);", "let (last, limit) = (nodes as i32, limit as i32);"),
 ("node word assert", "assert!((word & FLAT_MASK) as usize <= self.tape.limit);", ""),
 ("node zero fill", "self.a[at..at + L::STRIDE - 2].fill(0);", ""),
 ("append_to assert", "assert!(id < self.nodes && *tail < self.nodes);", ""),
 ("close assert", "assert!(head < self.nodes && tail < self.nodes);", ""),
]
env = dict(os.environ, CARGO_TARGET_DIR=str(root / "target"), CARGO_PROFILE_RELEASE_LTO="off",
           CARGO_PROFILE_RELEASE_CODEGEN_UNITS="16")
only = set(sys.argv[2:])
res = []
try:
    for name, old, new in M:
        if only and name not in only:
            continue
        n = orig.count(old)
        if n != 1:
            print(f"BAD   {name}: occurs {n}x", flush=True); res.append((name, "bad")); continue
        f.write_text(orig.replace(old, new))
        t = time.time()
        try:
            p = subprocess.run(["cargo", "test"] + ([] if os.environ.get("MUT_DEBUG") else ["--release"]) + ["--lib", "-q", "narrow_tests"], cwd=root,
                               env=env, capture_output=True, text=True, timeout=900)
            out = p.stdout + p.stderr
            if "error[" in out or "could not compile" in out:
                r = "build-error"
            else:
                r = "caught" if p.returncode != 0 else "SURVIVED"
        except subprocess.TimeoutExpired:
            r = "caught(timeout)"
        print(f"{r:16} {name} ({time.time()-t:.0f}s)", flush=True); res.append((name, r))
finally:
    f.write_text(orig)
print("summary:", {k: sum(1 for _, r in res if r == k) for k in set(r for _, r in res)})
