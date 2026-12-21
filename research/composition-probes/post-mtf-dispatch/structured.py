"""Corrupt and non-encoder block differential, with private route observations."""
from collections import Counter
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

import parity
import screen

HERE = screen.HERE
PIN = "bfec3a06e3ba0d441a2131bbf91120a4531afb79"
MASKS = {1: "sparse", 2: "sparse_retry", 4: "dense", 8: "dense_retry", 16: "growth",
         32: "cap_prepass", 64: "too_small", 128: "stream_fallback"}


def observe(bit):
    return f"crate::OBSERVED.fetch_or({bit}, std::sync::atomic::Ordering::Relaxed);\n"


def generate(src, cases, target):
    with subprocess.Popen(["git", "archive", PIN, "Cargo.toml", "Cargo.lock", "README.md",
                           "rust-toolchain.toml", "src", "examples", "tests", "benches"],
                          cwd=screen.ROOT, stdout=subprocess.PIPE) as git:
        subprocess.run(["tar", "-x", "-C", src], stdin=git.stdout, check=True)
        assert git.wait() == 0
    shutil.copy2(HERE / "structured.rs", src / "tests/structured.rs")
    with (src / "src/lib.rs").open("a") as output:
        print("\npub static OBSERVED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);", file=output)
    parent = src / "src/pooled/par_fused.rs"
    cut = "    let dec = StreamDecoder::new(threads, SLOTS_PER_THREAD * threads.max(1), k);"
    parent.write_text(screen.change(parent.read_text(), cut, observe(128) + cut))
    kernel = src / "src/open.rs"
    cut = "                    if let Some(route) = &mut self.routing {"
    kernel.write_text(screen.change(kernel.read_text(), cut, observe(32) + cut))
    file = src / "src/open/dispatch.rs"
    s = file.read_text()
    cut = "if !(4096..=900_000).contains(&n) || p as usize >= n {"
    s = screen.change(s, cut, cut + "\n" + observe(64))
    cut = "return try_sparse(recs, n, p as usize, out).then_some(RunsInvertResult::Inverted);"
    s = screen.change(s, cut, "let ok = try_sparse(recs, n, p as usize, out);\n"
                      + observe("if ok {1} else {2}") + "return ok.then_some(RunsInvertResult::Inverted);")
    cut = "out.reserve_exact(n / 5 * 259 + n % 5 + 384);"
    s = screen.change(s, cut, observe(16) + cut)
    cut = "rle::unrle(&self.raw, out, k).ok()?;"
    s = screen.change(s, cut, "let result = rle::unrle(&self.raw, out, k);\n"
                      + observe("if result.is_ok() {4} else {8}") + "result.ok()?;")
    file.write_text(s)
    env = {**os.environ, "CARGO_TARGET_DIR": str(target), "RUSTFLAGS": "", "CASES": str(cases)}
    env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    subprocess.run(["cargo", "test", "--locked", "--test", "structured", "--features",
                    "post-mtf-dispatch"], cwd=src, env=env, check=True)


def controls(work, original):
    arms = ["base", "star", "route"]
    if original is None:
        original = work / "transcripts"
        original.mkdir(exist_ok=True)
        for arm in arms:
            parity.build(original, arm)
    else:
        saved = json.loads((HERE / "parity.json").read_text())
        for arm in arms:
            assert saved["builds"][arm]["digest"] == screen.sha(original / arm)
    return [subprocess.Popen([original / a], stdin=subprocess.PIPE, stdout=subprocess.PIPE) for a in arms]


def compare(cases, procs):
    outcomes = Counter()
    seen = {k: Counter() for k in ("detect", "scalar")}
    digest = hashlib.sha256()
    files = sorted(cases.glob("*.bz2"))
    assert len(files) == 168
    for path in files:
        compressed = path.read_bytes()
        digest.update(len(compressed).to_bytes(4, "little"))
        digest.update(compressed)
        for threads in (1, 4, 10):
            mask, scalar, line = path.with_suffix(f".{threads}").read_bytes().split(b" ", 2)
            raw = path.with_suffix(f".{threads}.raw").read_bytes()
            for p in procs:
                text, data = parity.transcript(p, compressed, threads)
                assert (line, raw) == (text, data), (path.name, threads, p.args, text, line)
            _, flag, kind = line.decode().split(" ", 2)
            status = "success" if kind.startswith("Ok") else kind.split("kind: ")[1].split()[0].rstrip(",")
            outcomes[flag + "/" + status] += 1
            for k, field in (("detect", mask), ("scalar", scalar)):
                for bit, name in MASKS.items():
                    if int(field) & bit:
                        seen[k][name] += 1
            digest.update(line)
            digest.update(raw)
    assert all(set(v) == set(MASKS.values()) for v in seen.values()), seen
    return dict(pin=PIN, controls=screen.PIN, earlier_route=parity.ROUTE,
                streams=len(files), threads=[1, 4, 10], transcripts=sum(outcomes.values()),
                coverage=seen, fallback_and_status=outcomes, stream_transcript_sha256=digest.hexdigest())


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("work", type=Path)
    ap.add_argument("result", type=Path)
    ap.add_argument("--reuse", type=Path, help="verified original parity work directory")
    args = ap.parse_args()
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=work) as temp:
        cases = Path(temp) / "fixtures"
        cases.mkdir()
        generate(Path(temp), cases, work / "target")
        procs = controls(work, args.reuse)
        try:
            report = compare(cases, procs)
        finally:
            for p in procs:
                p.stdin.close()
                assert p.wait() == 0
    args.result.write_text(json.dumps(report, indent=2) + "\n")
    print(report)


if __name__ == "__main__":
    main()
