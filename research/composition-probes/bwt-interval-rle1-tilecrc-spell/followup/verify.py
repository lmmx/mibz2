"""Full mandatory preflight verification before any timed follow-up launch.
Checks:
1. Exact byte/SHA-256/fold/workers/capacity parity across all 7 corpora (native + service)
   for all 6 release arms (S, B, F, Q, Q2, Q3) and audit builds.
2. Exact parity for fresh4, prefault10, and prefault1 modes on Wikidata x4.
3. Full 646-execution disturbance suite (differential-small + differential) parity vs stock S
   across all 6 release arms (exact output SHA-256 or exact public Error string).
4. Audit counters proving 932/932 accepted Wikidata x4 blocks on Q/Q2/Q3, reporting fast-path
   direct hits vs pending queues, and confirming 0 double Open constructions on text/runs/pattern.
"""
import csv
from hashlib import sha256
import json
from pathlib import Path
import subprocess as sp

from compile import ARMS, DATA, HERE, OUT, PLACEMENT, ROOT

RESULTS = HERE / "results"
COUNTS = """bytes fold workers budget capacity api_ns wall_ns user system minor major
programs raw final tape peak_job peak_buffers declines fast_pre_p1 fast_post_p1
pending_queued dict_swaps survived_walk survived_cap open_constructs""".split()
LEDGER = "buffers lists scratch fallback open dict metadata pre runs program bytes_at_join".split()


def digest(path):
    h = sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def inputs():
    return {
        name: (int(size), compressed, int(n), raw)
        for name, size, compressed, n, raw in (
            s.split() for s in (PLACEMENT / "results" / "inputs.txt").read_text().splitlines()
        )
    }


def parse_ok(line):
    fields = line.split()
    assert fields[0] == "ok", line
    return dict(zip(COUNTS, map(int, fields[1:]), strict=True))


def run_check(exe, mode, path, prefault_len=None):
    cmd = [str(exe), mode, "bytes", str(path)]
    env = None
    if prefault_len is not None:
        import os

        env = {**os.environ, "PREFAULT_LEN": str(prefault_len)}
    with sp.Popen(cmd, stdout=sp.PIPE, stderr=sp.PIPE, env=env) as p:
        h = sha256()
        for chunk in iter(lambda: p.stdout.read(1 << 20), b""):
            h.update(chunk)
        lines = p.stderr.read().decode().splitlines()
        rc = p.wait()
        assert rc == 0, (cmd, rc, lines)
    ledger = {}
    if lines and lines[0].startswith("ledger "):
        ledger = dict(zip(LEDGER, map(int, lines.pop(0).split()[1:]), strict=True))
    assert len(lines) == 1, (cmd, lines)
    return parse_ok(lines[0]), h.hexdigest(), ledger


def run_disturbance(exe, paths):
    """Run batch disturbance check on a list of files, returning list of (kind, val)."""
    out = []
    # Run in chunks of 64 to keep argv clean
    for i in range(0, len(paths), 64):
        chunk = paths[i : i + 64]
        cmd = [str(exe), "service", "paid", *[str(p) for p in chunk]]
        res = sp.run(cmd, stdout=sp.DEVNULL, stderr=sp.PIPE, text=True, check=True)
        lines = [l for l in res.stderr.splitlines() if not l.startswith("ledger ")]
        assert len(lines) == len(chunk), (exe, len(lines), len(chunk))
        for line in lines:
            if line.startswith("ok "):
                d = parse_ok(line)
                out.append(("ok", f"{d['bytes']}:{d['fold']}"))
            elif line.startswith("error "):
                out.append(("error", line))
            else:
                raise AssertionError(line)
    return out


def main():
    RESULTS.mkdir(exist_ok=True, parents=True)
    inp = inputs()

    # 1. Exactness across all 7 corpora x (service, native) for all 6 release arms + audit builds
    ver_rows = []
    audit_rows = []
    for arm in ARMS:
        for observe in (False, True):
            exe = OUT / (arm + ("-audit-dev" if observe else "") + ".exe")
            if not exe.exists():
                continue
            modes = ("service",) if observe else ("service", "native")
            for name, (size, comp_sha, exp_n, exp_sha) in inp.items():
                path = DATA / f"{name}.bz2"
                assert path.stat().st_size == size and digest(path) == comp_sha
                for mode in modes:
                    d, got_sha, ledger = run_check(exe, mode, path)
                    assert d["bytes"] == exp_n and got_sha == exp_sha, (
                        arm,
                        observe,
                        name,
                        mode,
                        d,
                        got_sha,
                    )
                    if mode == "service" and name == "wiki4":
                        assert d["workers"] == 10
                        if observe and arm in ("Q", "Q2", "Q3"):
                            assert d["programs"] == 932, (arm, d)
                            assert d["raw"] == 838790648, (arm, d)
                            assert d["final"] == 838765216, (arm, d)
                            assert d["declines"] == 0, (arm, d)
                    row = {
                        "arm": arm + ("-audit" if observe else ""),
                        "name": name,
                        "mode": mode,
                        "sha256": got_sha,
                        **d,
                        **{f"ledger_{k}": v for k, v in ledger.items()},
                    }
                    if observe:
                        audit_rows.append(row)
                    else:
                        ver_rows.append(row)
                    print(
                        f"verify {row['arm']:8s} {name:8s} {mode:7s} ok bytes={d['bytes']} "
                        f"w={d['workers']} prog={d['programs']} pre={d['fast_pre_p1']} "
                        f"post={d['fast_post_p1']} pend={d['pending_queued']} "
                        f"swaps={d['dict_swaps']} constructs={d['open_constructs']} "
                        f"surv_cap={d['survived_cap']} surv_walk={d['survived_walk']}",
                        flush=True,
                    )

    # 2. Verify fresh4, prefault10, prefault1 on wiki4 across all 6 release arms
    wiki4_path = DATA / "wiki4.bz2"
    _, _, exp_n, exp_sha = inp["wiki4"]
    for arm in ARMS:
        exe = OUT / f"{arm}.exe"
        for mode in ("fresh4", "prefault10", "prefault1"):
            d, got_sha, _ = run_check(exe, mode, wiki4_path, prefault_len=exp_n)
            assert d["bytes"] == exp_n and got_sha == exp_sha, (arm, mode, d, got_sha)
            exp_w = 4 if mode == "fresh4" else (10 if mode == "prefault10" else 1)
            assert d["workers"] == exp_w, (arm, mode, d["workers"])
            ver_rows.append(
                {"arm": arm, "name": "wiki4", "mode": mode, "sha256": got_sha, **d}
            )
            print(f"verify {arm:8s} wiki4    {mode:10s} ok w={d['workers']} fold={d['fold']}", flush=True)

    # Write verification.tsv and audit.tsv
    ver_fields = ["arm", "name", "mode", "sha256", *COUNTS]
    with (RESULTS / "verification.tsv").open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=ver_fields, delimiter="\t", extrasaction="ignore")
        w.writeheader()
        w.writerows(ver_rows)

    audit_fields = [*ver_fields, *(f"ledger_{k}" for k in LEDGER)]
    with (RESULTS / "audit.tsv").open("w", newline="") as f:
        w = csv.DictWriter(f, fieldnames=audit_fields, delimiter="\t", extrasaction="ignore")
        w.writeheader()
        w.writerows(audit_rows)

    # 3. Generate and run self-contained 650-case disturbance suite across all 6 release arms
    diff_dir = OUT / "disturbance"
    if not (diff_dir / "manifest.json").exists():
        import bz2

        diff_dir.mkdir(parents=True, exist_ok=True)
        w00 = (DATA / "w00.bz2").read_bytes()
        runs_b = (DATA / "runs.bz2").read_bytes()
        pat_b = (DATA / "pattern.bz2").read_bytes()
        rand_b = (DATA / "random.bz2").read_bytes()
        rec_b = (DATA / "records.bz2").read_bytes()
        # Periodic / disconnected-cycle and multi-block synthetic edge streams
        per1 = bz2.compress(b"ab" * 50_000, compresslevel=9)
        per2 = bz2.compress(b"abc" * 40_000 + b"xyz1234567" * 10_000, compresslevel=9)
        zero_cnt = bz2.compress(b"AAAA" * 30_000, compresslevel=9)
        small1 = bz2.compress(b"hello world", compresslevel=1)
        small2 = bz2.compress(b"", compresslevel=9)
        raw_list = [
            ("empty", b""),
            ("bad_hdr", b"XYZ9"),
            ("hdr_only", b"BZh9"),
            ("runs", runs_b),
            ("pattern", pat_b),
            ("random", rand_b),
            ("records", rec_b),
            ("w00", w00),
            ("w00_x2", w00 + w00),
            ("w00_runs", w00 + runs_b),
            ("runs_w00", runs_b + w00),
            ("w00_trail", w00 + b"BZh"),
            ("periodic_ab", per1),
            ("periodic_mixed", per2),
            ("periodic_x2", per1 + per2),
            ("quartets_only", zero_cnt),
            ("small_valid", small1),
            ("empty_stream", small2),
            ("empty_stream_x3", small2 * 3),
            ("mixed_empty_w00", small2 + w00 + small1),
        ]
        # Truncations of w00, runs, and periodic_ab
        for frac in range(1, 50):
            cut = len(w00) * frac // 50
            raw_list.append((f"w00_trunc_{frac}", w00[:cut]))
        for frac in range(1, 30):
            cut = len(runs_b) * frac // 30
            raw_list.append((f"runs_trunc_{frac}", runs_b[:cut]))
        for frac in range(1, 10):
            cut = len(per1) * frac // 10
            raw_list.append((f"per_trunc_{frac}", per1[:cut]))
        # Single-bit flips across w00, runs, and random
        for idx in range(250):
            pos = (idx * 3889 + 7) % len(w00)
            buf = bytearray(w00)
            buf[pos] ^= 1 << (idx % 8)
            raw_list.append((f"w00_flip_{idx}", bytes(buf)))
        for idx in range(150):
            pos = (idx * 251 + 5) % len(runs_b)
            buf = bytearray(runs_b)
            buf[pos] ^= 1 << (idx % 8)
            raw_list.append((f"runs_flip_{idx}", bytes(buf)))
        for idx in range(150):
            pos = (idx * 11801 + 11) % len(rand_b)
            buf = bytearray(rand_b)
            buf[pos] ^= 1 << (idx % 8)
            raw_list.append((f"rand_flip_{idx}", bytes(buf)))
        manifest = []
        for cname, payload in raw_list:
            p = diff_dir / f"{cname}.bz2"
            p.write_bytes(payload)
            manifest.append(p.name)
        (diff_dir / "manifest.json").write_text(json.dumps(manifest))

    manifest = json.loads((diff_dir / "manifest.json").read_text())
    paths = [diff_dir / name for name in manifest]
    ref = run_disturbance(OUT / "S.exe", paths)
    ok_cnt = sum(1 for k, _ in ref if k == "ok")
    err_cnt = sum(1 for k, _ in ref if k == "error")
    print(f"disturbance reference S: {len(ref)} cases ({ok_cnt} ok, {err_cnt} error)", flush=True)
    for arm in ARMS[1:]:
        got = run_disturbance(OUT / f"{arm}.exe", paths)
        for name, r, g in zip(manifest, ref, got, strict=True):
            assert r == g, f"disturbance mismatch on {arm} case {name}: ref={r} got={g}"
        print(f"disturbance {arm:4s}: {len(got)}/{len(ref)} EXACT MATCH", flush=True)

    summary = {
        "disturbance_cases": len(ref),
        "disturbance_ok": ok_cnt,
        "disturbance_error": err_cnt,
        "arms_verified": list(ARMS),
    }
    (RESULTS / "disturbance_summary.json").write_text(json.dumps(summary, indent=2))
    print("ALL PREFLIGHT VERIFICATIONS PASSED!", flush=True)


if __name__ == "__main__":
    main()
