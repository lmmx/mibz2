"""Scratch-only expansion tests. Keep the production run entirely separate."""
from __future__ import annotations

import argparse
import bz2
import concurrent.futures
import json
import os
from pathlib import Path
import random
import shutil
from statistics import median
import subprocess
import tempfile

import codegen
import screen

HERE = Path(__file__).resolve().parent
CUT = "            if rle::unrle(&self.raw, out, k).is_err() {"


def change(src, arm):
    if arm == "supplied":
        # Calibration only, supplied for the one training block.
        return screen.change(src, CUT, "            out.reserve_exact(2_500_444 + 384);\n" + CUT)
    if arm == "bounded":
        hint = """            if n < bwt::MIN_SEGMENTED && self.raw[..n.min(256)].windows(5)
                    .any(|w| w[4] >= 128 && w[0] == w[1] && w[0] == w[2] && w[0] == w[3]) {
                out.reserve_exact(n / 5 * 259 + n % 5 + 384);
            }
"""
        return screen.change(src, CUT, hint + CUT)
    if arm in ("sized", "tiled"):
        plan = """
            let Ok(len) = rle::plan(&self.raw, _runs, k) else { return NotHandled; };
"""
        if arm == "sized":
            return screen.change(src, CUT, plan + "            out.reserve_exact(len + 384);\n" + CUT)
        body = """            out.reserve_exact(len);
            let (mut from, mut at, mut state) = (0, 0, !0u32);
            for &(pos, byte, extra) in _runs.iter() {
                let pos = pos as usize;
                out.extend_from_slice(&self.raw[from..pos]);
                out.resize(out.len() + 4 + usize::from(extra), byte);
                from = pos + 5;
                if out.len() - at >= 32768 {
                    state = crc::update_with(state, &out[at..at+32768], k);
                    at += 32768;
                }
            }
            out.extend_from_slice(&self.raw[from..]);
            assert_eq!(len, out.len());
            return FinishedCrc(!crc::update_with(state, &out[at..], k));"""
        return screen.change(src, CUT + """
                return NotHandled;
            }
            return FinishedCrc(crc::crc32(out, k));""", plan + body)
    raise ValueError(arm)


def compile_one(work, build, arm):
    dest = work / build / arm
    dest.mkdir(parents=True, exist_ok=True)
    features = screen.COMMON + [screen.FLAGS[x] for x in "RBS"]
    rustc = subprocess.check_output(["rustc", "-V"], text=True).strip()
    assert rustc == "rustc 1.99.1 (58cf8f9c3 2026-10-13)"
    with tempfile.TemporaryDirectory(dir=dest) as scratch:
        src = Path(scratch)
        screen.stage(src, "staged")
        p = src / "src/pooled/probe.rs"
        p.write_text(change(p.read_text(), arm))
        proof = dict(build=build, arm=arm, parent=screen.PIN, compiler=rustc, features=features,
                     rustflags=screen.BUILDS[build], probe=screen.sha(p))
        env = {**os.environ, "RUSTFLAGS": screen.BUILDS[build], "CARGO_TARGET_DIR": str(src / "target")}
        env.pop("CARGO_ENCODED_RUSTFLAGS", None)
        subprocess.run(["cargo", "build", "--release", "--locked", "--bin", "block_screen",
                        "--features", ",".join(features)], cwd=src, env=env, check=True)
        exe = dest / "block_screen"
        shutil.copy2(src / "target/release/block_screen", exe)
        check = codegen.asm_check.check_binary(exe, build, set("RBSM"), True)
        assert check["ok"], check["errors"]
        dis = codegen.asm_check.disasm(exe)
        for name in ("probe::Other<1>", "fill_avx2_trusted", "mibz2::crc::clmul_update"):
            assert codegen.asm_check.extract_fn(dis, name)[0], name
    (dest / "extra.json").write_text(json.dumps(dict(**proof, exe=screen.sha(exe),
                                              details=check["details"]), indent=2) + "\n")


def growth_inputs(work):
    """Vary compressibility, alphabet and run lengths at fixed final length."""
    files = []
    for i in range(24):
        rng = random.Random(3853 + i)
        alpha = [4, 16, 64, 245][i % 4]
        base = [120, 360, 960, 1700, 3500, 7200][i // 4]
        alphabet = rng.sample(range(256), alpha)
        raw = bytearray()
        while len(raw) < 2_500_444:
            raw.extend(bytes([rng.choice(alphabet)]) * rng.randint(base, 3 * base))
        del raw[2_500_444:]
        path = work / f"growth-{i:02}.bz2"
        (work / "reference" / path.stem).write_bytes(raw)
        path.write_bytes(bz2.compress(raw))
        files.append(path)
    return files


def experiment(work, result, new, paths, cpu, start=0, rounds=4):
    jobs = [(work, layout, arm) for layout in screen.BUILDS for arm in new if start == 0]
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        futures = [pool.submit(compile_one, *job) for job in jobs]
        for f in futures:
            f.result()
    os.sched_setaffinity(0, {cpu})
    arms = ["base", "RBS", "staged", *new]
    ref = work / "reference"
    for path in paths:
        assert bz2.decompress(path.read_bytes()) == (ref / path.stem).read_bytes()
    out = dict(cpu=cpu, start=start, rounds=rounds, files={p.stem: screen.sha(p) for p in paths}, builds={}, samples={})
    for layout in screen.BUILDS:
        times = {p.stem: {arm: [] for arm in arms} for p in paths}
        procs = {}
        try:
            for arm in arms:
                home = work / layout / arm
                exe = home / "block_screen"
                manifest = home / ("extra.json" if arm in new else "build.json")
                proof = json.loads(manifest.read_text())
                assert proof["exe"] == screen.sha(exe)
                out["builds"][layout + "/" + arm] = proof
                child = subprocess.Popen([str(exe), str(ref), *map(str, paths)],
                                         text=True, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
                procs[arm] = child
                rows = screen.ask(child, "check")
                ids = [r.split()[:9] for r in rows]
                assert len(rows) == len(paths) and all(row[1] == "0" for row in ids)
                if arm == arms[0]:
                    out.setdefault("blocks", ids)
                assert ids == out["blocks"]
            for i, order in enumerate(screen.order(arms[1:] + arms[:1] if "bounded" in new else arms)):
                if i < start:
                    continue
                if i == start + rounds:
                    break
                for arm in order:
                    rows = screen.ask(procs[arm], "sweep")
                    assert [x.split()[:3] for x in rows] == [x[:3] for x in ids]
                    for x in rows:
                        name, _, _, ns = x.split()
                        times[name][arm].append(int(ns))
        finally:
            for proc in procs.values():
                proc.stdin.close()
                proc.wait()
        out["samples"][layout] = times
        for name, cols in times.items():
            print(layout, name, {k: round(median(v) / median(cols["RBS"]), 4)
                                 for k, v in cols.items()}, flush=True)
    result.write_text(json.dumps(out, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("result", type=Path)
    parser.add_argument("--cpu", type=int, default=1)
    parser.add_argument("--bounded", action="store_true")
    parser.add_argument("--paid", action="store_true")
    parser.add_argument("--second", action="store_true")
    args = parser.parse_args()
    work = args.work.resolve()
    path, digest = screen.FILES["runs"]
    assert screen.sha(path) == digest and len((work / "reference/runs").read_bytes()) == 2_500_444
    if args.bounded:
        experiment(work, args.result, ["bounded"], growth_inputs(work), args.cpu, rounds=12)
    elif args.paid:
        experiment(work, args.result, ["sized", "tiled"], growth_inputs(work), args.cpu, rounds=8)
    elif args.second:
        experiment(work, args.result, ["supplied"], [path, *growth_inputs(work)], args.cpu, start=4)
    else:
        experiment(work, args.result, ["supplied"], [path], args.cpu)


if __name__ == "__main__":
    main()
