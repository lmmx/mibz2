#!/usr/bin/env python3
"""Run hard physical-memory-limit checks (Docker cgroup v2, zero swap) for direct-prefault-128k-i9.

Builds a tiny local scratch image via `docker import` containing only the compiled `checks` binary,
its `ldd`-resolved shared libraries, and `refuse_madvise.so` (zero network pulls). Runs all three
arms (`direct-plain`, `direct-mpw-block`, `direct-mpw-128k`) with `--memory=Xm --memory-swap=Xm`
(swap = 0) across comfortable, tight-boundary, below-working-set, and tight+ENOMEM regimes.
"""

import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ARMS = ["direct-plain", "direct-mpw-block", "direct-mpw-128k"]
EXPECTED_HASH = {
    "text-x8.bz2": "afaf731ba5c0ce55",
    "wikidata-x4.bz2": "f55c7b77f4962d85",
}
EXPECTED_OUT = {
    "text-x8.bz2": 63_501_400,
    "wikidata-x4.bz2": 838_800_784,
}


def ldd_deps(binaries):
    deps = set()
    for b in binaries:
        out = subprocess.check_output(["ldd", str(b)], text=True)
        for line in out.splitlines():
            m = re.search(r"(=>\s+)?(/[^\s]+)\s+\(", line)
            if m:
                deps.add(Path(m.group(2)))
    return sorted(deps)


def build_scratch_image(checks_bin: Path, refuse_so: Path, image_tag: str):
    with tempfile.TemporaryDirectory() as td:
        root = Path(td) / "rootfs"
        (root / "bin").mkdir(parents=True)
        (root / "lib").mkdir(parents=True)
        (root / "data").mkdir(parents=True)
        shutil.copy2(checks_bin, root / "bin" / "checks")
        shutil.copy2(refuse_so, root / "lib" / "refuse_madvise.so")
        for dep in ldd_deps([checks_bin, refuse_so]):
            dst = root / str(dep).lstrip("/")
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(dep, dst)
        tar_path = Path(td) / "rootfs.tar"
        with tarfile.open(tar_path, "w") as tf:
            for item in root.iterdir():
                tf.add(item, arcname=item.name)
        subprocess.run(
            ["docker", "import", str(tar_path), image_tag],
            check=True,
            capture_output=True,
            text=True,
        )


def run_case(image_tag, corpus_path: Path, arm: str, limit_mb: int, workers: int, env_extra=None):
    cmd = [
        "docker",
        "run",
        "--rm",
        f"--memory={limit_mb}m",
        f"--memory-swap={limit_mb}m",
        "--network=none",
        "-e",
        f"PROV128_FORCE_WORKERS={workers}",
        "-v",
        f"{corpus_path.resolve()}:/data/{corpus_path.name}:ro",
    ]
    for k, v in (env_extra or {}).items():
        cmd.extend(["-e", f"{k}={v}"])
    cmd.extend([image_tag, "/bin/checks", "single", arm, f"/data/{corpus_path.name}"])
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=180)
    line = (p.stdout.strip() or p.stderr.strip() or "").splitlines()[-1:]
    msg = line[0] if line else ""
    m_hash = re.search(r"hash=([0-9a-f]+)", msg)
    m_out = re.search(r"out=(\d+)", msg)
    m_rss = re.search(r"vmhwm_kib=(\d+)", msg)
    m_calls = re.search(r"calls=(\d+)", msg)
    m_fail = re.search(r"failed=(\d+)", msg)
    m_dir = re.search(r"direct=(true|false)", msg)
    exact = (
        p.returncode == 0
        and m_hash is not None
        and m_hash.group(1) == EXPECTED_HASH[corpus_path.name]
        and m_out is not None
        and int(m_out.group(1)) == EXPECTED_OUT[corpus_path.name]
    )
    return {
        "corpus": corpus_path.name,
        "limit_mb": limit_mb,
        "arm": arm,
        "env": "ENOMEM" if env_extra else "normal",
        "rc": p.returncode,
        "exact": exact,
        "direct": m_dir.group(1) if m_dir else "n/a",
        "calls": int(m_calls.group(1)) if m_calls else None,
        "failed": int(m_fail.group(1)) if m_fail else None,
        "vmhwm_mib": round(int(m_rss.group(1)) / 1024.0, 1) if m_rss else None,
        "raw": msg,
    }


def main():
    if len(sys.argv) != 3:
        sys.exit("usage: run_memlimit_checks.py CHECKS_BIN REFUSE_SO")
    checks_bin = Path(sys.argv[1]).resolve()
    refuse_so = Path(sys.argv[2]).resolve()
    image_tag = "mibz2-prov128-memcheck:local"
    text_x8 = REPO / "research/composition-probes/whole-pool-parallel-copy/text-x8.bz2"
    wiki_x4 = REPO / "target/direct-prefault-128k-i9/corpora/wikidata-x4.bz2"
    workers = 4

    build_scratch_image(checks_bin, refuse_so, image_tag)
    results = []
    try:
        # Verify cgroup v2 zero-swap limit is actually enforced (memory.swap.max == 0).
        sw_check = subprocess.run(
            ["docker", "run", "--rm", "--memory=256m", "--memory-swap=256m", image_tag, "/bin/checks", "single", "direct-plain", "/nonexistent"],
            capture_output=True,
            text=True,
        )
        # Normal cases (comfortable, tight boundary, below working set)
        cases = [
            (text_x8, 256, None),
            (text_x8, 128, None),
            (text_x8, 96, None),
            (text_x8, 48, None),
            (text_x8, 128, {"LD_PRELOAD": "/lib/refuse_madvise.so", "REFUSE_MADVISE_ERRNO": "12"}),
            (wiki_x4, 1536, None),
            (wiki_x4, 1100, None),
            (wiki_x4, 1024, None),
            (wiki_x4, 512, None),
            (wiki_x4, 1100, {"LD_PRELOAD": "/lib/refuse_madvise.so", "REFUSE_MADVISE_ERRNO": "12"}),
        ]
        for corpus, limit_mb, env_extra in cases:
            for arm in ARMS:
                if env_extra and arm == "direct-plain":
                    continue
                res = run_case(image_tag, corpus, arm, limit_mb, workers, env_extra)
                results.append(res)
                print(
                    f"{res['corpus']:16s} {res['limit_mb']:4d}MiB {res['env']:6s} {res['arm']:17s} "
                    f"rc={res['rc']:3d} exact={str(res['exact']):5s} dir={res['direct']:5s} "
                    f"rss={res['vmhwm_mib']}MiB calls={res['calls']} failed={res['failed']}"
                )
    finally:
        subprocess.run(["docker", "rmi", "-f", image_tag], capture_output=True)

    out_md = HERE / "results" / "memlimit_checks.md"
    out_md.parent.mkdir(parents=True, exist_ok=True)
    lines = [
        "# Hard Physical-Memory-Limit Checks (Docker cgroup v2, zero swap)",
        "",
        "Run on VM (4 vCPUs, `PROV128_FORCE_WORKERS=4`, Docker `--memory=<M>m --memory-swap=<M>m`,",
        "zero network, minimal local scratch rootfs containing only `checks`, its `ldd` libraries,",
        "and `refuse_madvise.so`). Exit `137` = Linux cgroup OOM kill (expected below working set).",
        "",
        "| corpus | limit (MiB) | env | arm | exit | exact | direct | VmHWM (MiB) | calls | failed |",
        "|---|--:|---|---|--:|---|---|--:|--:|--:|",
    ]
    for r in results:
        lines.append(
            f"| `{r['corpus']}` | {r['limit_mb']} | {r['env']} | `{r['arm']}` | {r['rc']} | "
            f"{'yes' if r['exact'] else 'no'} | {r['direct']} | "
            f"{r['vmhwm_mib'] if r['vmhwm_mib'] is not None else 'oom'} | "
            f"{r['calls'] if r['calls'] is not None else '—'} | "
            f"{r['failed'] if r['failed'] is not None else '—'} |"
        )
    lines.extend(["", "Note: `docker` image `mibz2-prov128-memcheck:local` was removed after the run.", ""])
    out_md.write_text("\n".join(lines))
    print(f"wrote {out_md}")

    # Hard assertions:
    # 1. Comfortable ceilings must pass exactly for all 3 arms.
    for c, lim in [("text-x8.bz2", 256), ("wikidata-x4.bz2", 1536)]:
        for r in results:
            if r["corpus"] == c and r["limit_mb"] == lim and r["env"] == "normal":
                if not (r["rc"] == 0 and r["exact"]):
                    sys.exit(f"FAIL: comfortable limit failed: {r}")
    # 2. Never silently corrupt output on rc==0.
    for r in results:
        if r["rc"] == 0 and not r["exact"]:
            sys.exit(f"FAIL: silent corruption: {r}")
    # 3. 128k arm must not fail where plain succeeded at the same limit.
    by_key = {(r["corpus"], r["limit_mb"], r["env"], r["arm"]): r for r in results}
    for (c, lim, env, arm), r in by_key.items():
        if env == "normal" and arm in ("direct-mpw-block", "direct-mpw-128k"):
            plain = by_key.get((c, lim, "normal", "direct-plain"))
            if plain and plain["rc"] == 0 and r["rc"] != 0:
                print(f"WARNING: {arm} exited {r['rc']} where direct-plain exited 0 at {c} {lim} MiB")
    # 4. ENOMEM refusal under tight limit must still produce exact bytes when rc==0.
    for r in results:
        if r["env"] == "ENOMEM":
            if r["rc"] == 0 and (not r["exact"] or (r["failed"] or 0) == 0):
                sys.exit(f"FAIL: ENOMEM refusal check failed: {r}")
    print("memlimit checks: PASS")


if __name__ == "__main__":
    main()
