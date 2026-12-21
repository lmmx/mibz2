"""Untimed, private observation of the registered 10-thread decode in both layouts."""
from __future__ import annotations

import argparse
from collections import Counter
import csv
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

import parity
import screen
from screen import HERE, change

PIN = "bfec3a06e3ba0d441a2131bbf91120a4531afb79"


def instrument(src):
    with subprocess.Popen(["git", "archive", PIN, "Cargo.toml", "Cargo.lock", "README.md",
                           "rust-toolchain.toml", "src", "examples", "tests", "benches"],
                          cwd=screen.ROOT, stdout=subprocess.PIPE) as git:
        subprocess.run(["tar", "-x", "-C", src], stdin=git.stdout, check=True)
        assert git.wait() == 0
    (src / "src/bin").mkdir(exist_ok=True)
    shutil.copyfile(HERE / "parity.rs", src / "src/bin/parity.rs")
    with (src / "src/lib.rs").open("a") as out:
        print("""
thread_local! {
    pub(crate) static SEEN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}
pub(crate) fn visit(code: u32) { SEEN.set(SEEN.get() | code); }
""", file=out)
    path = src / "src/pooled/par_fused.rs"
    text = path.read_text()
    cut = "    let dec = StreamDecoder::new(threads, SLOTS_PER_THREAD * threads.max(1), k);"
    text = change(text, cut, "    RECOVERY.store(true, std::sync::atomic::Ordering::Relaxed);\n" + cut)
    text += "\npub static RECOVERY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);\n"
    text = change(text, "let crc = b.crc;", "crate::SEEN.set(0); let mut rows = 0; let crc = b.crc;")
    text = change(text, "            take_buf(n)\n", "            rows = n; take_buf(n)\n")
    cut = "        if dec.syms.bytes.capacity() == 0 {"
    text = change(text, cut, '        if let Ok(v) = &bytes { eprintln!("{bit} {rows} {} {}", '
                  'v.len(), crate::SEEN.get()); }\n' + cut)
    path.write_text(text)
    path = src / "src/open.rs"
    text = path.read_text()
    cut = "let admission = Self::cap(recs.len(), n, p);"
    text = change(text, cut, cut + " crate::visit(if admission.is_some() {1} else {2});")
    cut = "                    if let Some(route) = &mut self.routing {"
    text = change(text, cut, "                    crate::visit(4);\n" + cut)
    cut = "                        Some(Ok(crc)) => {"
    text = change(text, cut, cut + " crate::visit(8);")
    path.write_text(text)
    path = src / "src/open/dispatch.rs"
    text = path.read_text()
    cut = "if !(4096..=900_000).contains(&n) || p as usize >= n {"
    text = change(text, cut, cut + " crate::visit(16);")
    cut = "return try_sparse(recs, n, p as usize, out).then_some(RunsInvertResult::Inverted);"
    text = change(text, cut, "let ok = try_sparse(recs, n, p as usize, out);"
                  " crate::visit(if ok {32} else {64}); return ok.then_some(RunsInvertResult::Inverted);")
    cut = "out.reserve_exact(n / 5 * 259 + n % 5 + 384);"
    text = change(text, cut, "crate::visit(128); " + cut)
    cut = "rle::unrle(&self.raw, out, k).ok()?;"
    text = change(text, cut, cut + " crate::visit(256);")
    path.write_text(text)


def describe(mask):
    if mask == 0:
        return "column"
    if mask == 1 + 8:
        return "open-fused"
    entry = mask & 7
    assert entry in (2, 1 + 4), f"late refusal or unknown route {mask}"
    kind = "count" if entry == 2 else "cap"
    action = {16: "small", 32: "sparse", 64: "retry", 256: "staged", 256 + 128: "reserved"}
    return kind + "/" + action[mask - entry]


def check(exe, ref, layout):
    with (HERE / f"paired/{layout}.tsv").open() as src:
        rows = list(csv.DictReader(src, delimiter="\t"))
    result = {}
    for name, (compressed, _) in screen.FILES.items():
        copies, blocks = parity.REPS[name], screen.BLOCKS[name]
        offsets = {}
        for row in rows:
            if row["file"] == name:
                bit = int(row["bit"])
                assert bit not in offsets
                offsets[bit] = row
        assert len(offsets) == blocks
        run = subprocess.run([exe, compressed, ref / name, str(copies), str(blocks)],
                             check=True, capture_output=True, text=True)
        observed = {}
        for line in run.stderr.splitlines():
            bit, n, length, mask = map(int, line.split())
            copy, marker = divmod(bit, 8 * compressed.stat().st_size)
            assert copy < copies and (copy, marker) not in observed
            item = offsets[marker]
            assert n == int(item["n"]) and length == int(item["bytes"])
            route = describe(mask)
            if item["route"] != "segmented":
                assert item["route"] == route
            else:
                expected = ("small" if n < 4096 else "sparse" if 64 * int(item["r"]) < n
                            else "staged")
                assert route.split("/")[1].replace("reserved", "staged") == expected, (name, marker, route)
            observed[copy, marker] = route
        assert len(observed) == copies * blocks
        for copy in range(1, copies):
            assert all(observed[copy, m] == observed[0, m] for m in offsets)
        result[name] = dict(copies=copies, bytes=int(run.stdout),
                            original_counts=dict(sorted(Counter(observed[0, m] for m in offsets).items())))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("result", type=Path)
    args = parser.parse_args()
    work = args.work.resolve()
    ref = Path(screen.inputs(work)[0])
    results = {}
    with tempfile.TemporaryDirectory(dir=work) as dest:
        src = Path(dest)
        instrument(src)
        for layout, flags in screen.BUILDS.items():
            target = work / layout
            env = {**os.environ, "RUSTFLAGS": flags, "CARGO_TARGET_DIR": str(target)}
            env.pop("CARGO_ENCODED_RUSTFLAGS", None)
            subprocess.run(["cargo", "build", "--release", "--locked", "--features",
                            "post-mtf-dispatch", "--bin", "parity"], cwd=src, env=env, check=True)
            results[layout] = check(target / "release/parity", ref, layout)
            print(layout, results[layout], flush=True)
    assert results["default"] == results["jcc32"]
    total = sum(row["bytes"] for row in results["default"].values())
    assert total == 979105736
    args.result.write_text(json.dumps(dict(pin=PIN, threads=10, layouts=list(results),
                                           bytes_per_layout=total, files=results["default"]),
                                      indent=2) + "\n")


if __name__ == "__main__":
    main()
