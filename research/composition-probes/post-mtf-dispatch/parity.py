"""Full-byte delivery and exact error/fallback transcripts in private source copies."""
import argparse
from collections import Counter
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import random
import shutil
import subprocess
import tempfile

import screen

HERE = screen.HERE
ROUTE = "2a8961ca5d2b7d048f633b2a1a71f76ca517542b"
REPS = dict(wikidata=4, text=8, runs=8, pattern=8, records=4, random=4)


def build(work, arm):
    pin = ROUTE if arm == "route" else screen.PIN
    features = screen.COMMON.copy()
    if arm != "base":
        features += [screen.FLAGS[x] for x in "RBS"]
    if arm == "route":
        features.append("post-mtf-dispatch")
    with tempfile.TemporaryDirectory(dir=work) as dest:
        src = Path(dest)
        with subprocess.Popen(["git", "archive", pin, "Cargo.toml", "Cargo.lock", "README.md",
                               "rust-toolchain.toml", "src", "examples", "tests", "benches"],
                              stdout=subprocess.PIPE) as git:
            subprocess.run(["tar", "-x", "-C", src], stdin=git.stdout, check=True)
            assert git.wait() == 0
        path = src / "src/pooled/par_fused.rs"
        cut = "    let dec = StreamDecoder::new(threads, SLOTS_PER_THREAD * threads.max(1), k);"
        text = screen.change(path.read_text(), cut,
                             "    RECOVERY.store(true, std::sync::atomic::Ordering::Relaxed);\n" + cut)
        path.write_text(text + "\npub static RECOVERY: std::sync::atomic::AtomicBool = "
                        "std::sync::atomic::AtomicBool::new(false);\n")
        (src / "src/bin").mkdir(exist_ok=True)
        shutil.copyfile(HERE / "parity.rs", src / "src/bin/parity.rs")
        env = {**os.environ, "CARGO_TARGET_DIR": str(src / "target"), "RUSTFLAGS": ""}
        env.pop("CARGO_ENCODED_RUSTFLAGS", None)
        subprocess.run(["cargo", "build", "--release", "--locked", "--features",
                        ",".join(features), "--bin", "parity"], cwd=src, env=env, check=True)
        shutil.copy2(src / "target/release/parity", work / arm)
    return dict(pin=pin, features=features, digest=screen.sha(work / arm))


def cases():
    import bz2
    prefix = bz2.compress(b"completed prefix " * 153)
    rng = random.Random(3853)
    dense = b"".join(bytes([rng.randrange(256)]) * rng.randrange(50, 850) for _ in range(1100))
    for payload in (b"abccdae" * 9103, dense, rng.randbytes(65536)):
        data = bz2.compress(payload)
        for lead in (b"", prefix):
            yield lead + data
            for pos in sorted({0, 1, 2, 4, 6, 10, 13, 14, 17, len(data) // 2,
                               len(data) - 10, len(data) - 4, len(data) - 1}):
                yield lead + data[:pos]
            for pos in sorted({0, 2, 3, 4, 8, 10, 12, 14, 15, 16, 17, 20, 25,
                               len(data) - 1, len(data) - 6, *[rng.randrange(len(data)) for _ in range(24)]}):
                block = bytearray(data)
                block[pos] ^= 1 << rng.randrange(8)
                yield lead + block
            yield lead + data + b"BZh9"
            yield lead + data + b"trailing"
    yield b"BZh9" + b"1AY&SY" * 65537


def transcript(proc, case, threads):
    proc.stdin.write(bytes([threads]) + len(case).to_bytes(4, "little") + case)
    proc.stdin.flush()
    line = proc.stdout.readline()
    count = int(line.split(b" ", 1)[0])
    data = proc.stdout.read(count)
    assert len(data) == count
    return line, data


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path)
    p.add_argument("report", type=Path)
    args = p.parse_args()
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    arms = ("base", "star", "route")
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        builds = dict(zip(arms, pool.map(lambda arm: build(work, arm), arms)))
    ref = screen.inputs(work)[0]
    exact = {}
    for name, (path, _) in screen.FILES.items():
        values = [int(subprocess.check_output([work / arm, path, Path(ref) / name,
                                               str(REPS[name]), str(screen.BLOCKS[name])]))
                  for arm in arms]
        assert len(set(values)) == 1
        exact[name] = values[0]
        print("exact", name, values[0], flush=True)
    procs = [subprocess.Popen([work / arm], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
             for arm in arms]
    counts = Counter()
    digest = hashlib.sha256()
    try:
        for i, case in enumerate(cases()):
            for threads in (1, 4):
                replies = [transcript(proc, case, threads) for proc in procs]
                line, data = replies[0]
                assert all(reply == replies[0] for reply in replies), (i, threads, [r[0] for r in replies])
                _, flag, code = line.split(b" ", 2)
                counts[flag.decode() + "/" + code[:2].decode()] += 1
                digest.update(line)
                digest.update(data)
    finally:
        for proc in procs:
            proc.stdin.close()
            assert proc.wait() == 0
    result = dict(builds=builds, bytes_at_10_threads=exact, fallback_outcomes=counts,
                  cases=i + 1, threads=[1, 4], transcript_sha256=digest.hexdigest())
    args.report.write_text(json.dumps(result, indent=2) + "\n")
    print(counts)


if __name__ == "__main__":
    main()
