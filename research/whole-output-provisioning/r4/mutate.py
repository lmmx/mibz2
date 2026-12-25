#!/usr/bin/env python3
"""mutate.py WORKDIR [NAME...]: single edits to the prototype's own code; the `into::b5` tests must reject each.

The tests must also reject edits that only cost memory or time, where a test can see them.
"""

import os
import signal
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

INTO, MAP, KEPT, WHOLE = (
    "src/into.rs",
    "src/into/map.rs",
    "src/placed/contiguous/kept.rs",
    "src/whole.rs",
)
# the same tests, quicker to build after each edit
QUICK = {
    "CARGO_PROFILE_RELEASE_LTO": "off",
    "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "16",
    "CARGO_INCREMENTAL": "1",
}
EDITS = [
    (
        "map: extend when already long enough",
        MAP,
        "if len <= self.len {",
        "if len <= self.len / 2 {",
    ),
    (
        "map: record the length asked, not the mapping's",
        MAP,
        "self.len = new;",
        "self.len = new + 4096;",
    ),
    ("map: never extend", MAP, "if len <= self.len {", "if self.len > 0 || len <= self.len {"),
    ("map: ignore a refusal", MAP, "if p as isize == -1 {", "if p as isize == -2 {"),
    (
        "map: a fresh mapping instead of an extension",
        MAP,
        "if self.len == 0 {\n                sys::mmap(",
        "if self.len < usize::MAX {\n                sys::mmap(",
    ),
    (
        "map: only the target, never the need",
        MAP,
        "self.extend(target.max(want)).or_else(|| self.extend(want))",
        "self.extend(target)",
    ),
    ("map: release unmaps nothing", INTO, "self.room = Held::default();", ""),
    ("map: drop unmaps nothing", MAP, "if self.len != 0 {", "if self.len == 1 {"),
    (
        "map: drop unmaps one unit",
        MAP,
        "sys::munmap(self.ptr.as_ptr().cast(), self.len)",
        "sys::munmap(self.ptr.as_ptr().cast(), Self::UNIT)",
    ),
    (
        "map: the old pointer kept after a move",
        MAP,
        "self.ptr = core::ptr::NonNull::new(p.cast())?;",
        "if self.len == 0 { self.ptr = core::ptr::NonNull::new(p.cast())?; }",
    ),
    (
        "release: the scratch stays",
        INTO,
        "self.spare = Spare::default();\n        self.trace.room = 0;",
        "self.trace.room = 0;",
    ),
    (
        "public: an error keeps its growth",
        INTO,
        "if n.is_err() && ",
        "if n.is_err() && n.is_ok() && ",
    ),
    (
        "dispatch: the scratch survives a refusal",
        INTO,
        "*spare = Spare::default();\n        trace.warm = 0;",
        "trace.warm = 0;",
    ),
    ("plain: the prefix is not copied", INTO, "new[..at].copy_from_slice(&self.0[..at]);", ""),
    (
        "plain: a short prefix",
        INTO,
        "new[..at].copy_from_slice(&self.0[..at]);",
        "new[..at / 2].copy_from_slice(&self.0[..at / 2]);",
    ),
    (
        "plain: never fits",
        INTO,
        "if self.0.len() < len {",
        "if self.0.is_empty() && self.0.len() < len {",
    ),
    ("plain: the last output is not cleared", INTO, "self.0.clear();", ""),
    (
        "plain: held is the last output",
        INTO,
        "self.0.capacity()\n    }\n    fn fit",
        "self.0.len()\n    }\n    fn fit",
    ),
    ("plain: fit forgets the capacity", INTO, "self.0.resize(self.0.capacity(), 0);", ""),
    ("plain: growths are not counted", WHOLE, "*grows += usize::from(!out.is_empty());", ""),
    ("dispatch: the direct trace is lost", INTO, "trace.direct = true;", ""),
    (
        "public: one byte too few",
        INTO,
        "Ok(&out.room.bytes()[..n])",
        "Ok(&out.room.bytes()[..n.saturating_sub(1)])",
    ),
    (
        "direct: the next epoch restarts at 0",
        KEPT,
        "carry.rebind(&mut dst[at..])",
        "carry.rebind(&mut dst[at / 2..])",
    ),
    (
        "direct: the length forgets the prefix",
        KEPT,
        "at = end - state.tail.len();",
        "at = end - state.tail.len() - at;",
    ),
    ("direct: grows by too little", KEPT, "at.checked_add(need)?", "at.checked_add(need / 2)?"),
    (
        "direct: a growth ends the decode",
        KEPT,
        "if need == 0 {",
        "if need == 0 || trace.grows > 0 {",
    ),
    (
        "direct: grows past a fault",
        KEPT,
        "if !chained(data, &bits, &carry.plans, carry.front) {",
        "if false {",
    ),
    ("direct: grows a hundredfold", KEPT, "end.saturating_add(end / 2)", "end.saturating_mul(100)"),
    (
        "direct: the scratch is not kept",
        KEPT,
        "spare.decoders = mem::take(&mut decode.decoders);",
        "",
    ),
    (
        "general: the epoch restarts",
        WHOLE,
        "at += fill_epoch(&mut room.bytes()[at..]",
        "at += fill_epoch(&mut room.bytes()[at / 2..]",
    ),
    ("general: an error is dropped", WHOLE, "return r.map(|()| at);", "return Ok(at);"),
    (
        "general: growth keeps no prefix",
        WHOLE,
        "room.grow(at, want, len.saturating_mul(2))",
        "room.grow(0, want, len.saturating_mul(2))",
    ),
]


def run(job: tuple) -> tuple:
    work, i, (name, path, old, new) = job
    d = work / f"m{i % 3}"
    f = d / path
    text = f.read_text()
    if text.count(old) != 1:
        return name, f"BAD EDIT ({text.count(old)} matches)"
    f.write_text(text.replace(old, new))
    try:
        p = subprocess.Popen(
            ["cargo", "test", "-q", "--release", "--lib", "--", "into::"],
            cwd=d,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
            start_new_session=True,
            env=os.environ | QUICK,
        )
        try:
            said, _ = p.communicate(timeout=240)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)  # the test binary too, not cargo alone
            p.communicate()
            return name, "killed (hangs)"
        if "could not compile" in said:
            return name, "BAD EDIT (does not compile)"
        if "SIGKILL" in said:  # the system, short of memory: not the tests' verdict
            return name, "NO RESULT (out of memory)"
        return name, "SURVIVED" if p.returncode == 0 else "killed"
    finally:
        f.write_text(text)


def lane(jobs: list) -> list:
    done = []
    for j in jobs:
        done.append(run(j))
        print(f"{done[-1][1]:10} {done[-1][0]}", flush=True)
    return done


def main() -> None:
    work = Path(sys.argv[1])
    only = sys.argv[2:]  # substrings of the edits' names; none: all
    root = subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip()
    for k in range(3):
        (work / f"m{k}").mkdir(parents=True)
        subprocess.run(
            f"git -C {root} archive HEAD Cargo.toml Cargo.lock rust-toolchain.toml README.md src examples tests benches | tar -x -C {work}/m{k}",
            shell=True,
            check=True,
        )
    jobs = [(work, i, e) for i, e in enumerate(EDITS) if not only or any(o in e[0] for o in only)]
    with ThreadPoolExecutor(3) as pool:
        done = [
            r
            for part in pool.map(lane, [[j for j in jobs if j[1] % 3 == k] for k in range(3)])
            for r in part
        ]
    if any(w.startswith(("BAD", "SURVIVED", "NO RESULT")) for _, w in done):
        sys.exit(1)


if __name__ == "__main__":
    main()
