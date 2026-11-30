#!/usr/bin/env python3
"""Reproducible cold audit for synthesis pass 54 (master 58a0dd2d, 2026-11-30)."""

from __future__ import annotations

import csv
import hashlib
import io
import json
import statistics
import subprocess
import tarfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def git_bytes(*args: str) -> bytes:
    """Return raw stdout bytes from running git in the repo root."""
    return subprocess.check_output(["git", *args], cwd=ROOT)


def git_text(*args: str) -> str:
    """Return decoded UTF-8 stdout from running git in the repo root."""
    return git_bytes(*args).decode("utf-8", errors="replace")


def audit_preflight_bundles() -> None:
    """Verify SHA-256 digests, cell ratios, text drift, and pinned-4T routing in r1/r2 bundles."""
    print("=== 1. Physical i9 preflight bundles (0cabfed8 r2 vs d82e1a34 r1) ===")
    bundles = [
        (
            "r1-d82e1a34",
            "d82e1a34",
            "release-preflight/20261130T141350Z.tar.gz",
            "1b074865def0b0ce4d41b94aa81688df314cc75af77888d6b3955dc65becb029",
        ),
        (
            "r2-0cabfed8",
            "0cabfed8",
            "release-preflight/20261130T183121Z.tar.gz",
            "1252b7cbb0d942a65ebe2c243d82c6f55f3855938634023e964fc99012bc84bd",
        ),
    ]
    text_digests: dict[str, str] = {}
    for label, commit, tgz, expected_sha in bundles:
        blob = git_bytes("cat-file", "blob", f"{commit}:{tgz}")
        rec_sha = git_text("cat-file", "blob", f"{commit}:{tgz}.sha256").strip().split()[0]
        act_sha = hashlib.sha256(blob).hexdigest()
        assert act_sha == rec_sha == expected_sha, f"SHA-256 mismatch on {label}"
        with tarfile.open(fileobj=io.BytesIO(blob), mode="r:gz") as tf:
            pj = json.loads(
                tf.extractfile(
                    [m for m in tf.getmembers() if m.name.endswith("preflight.json")][0]
                ).read()
            )
            inp = (
                tf.extractfile([m for m in tf.getmembers() if m.name.endswith("inputs.txt")][0])
                .read()
                .decode()
            )
            clog = (
                tf.extractfile([m for m in tf.getmembers() if m.name.endswith("console.log")][0])
                .read()
                .decode(errors="replace")
            )
            for line in inp.splitlines():
                if line.startswith("corpus_text_sha256="):
                    text_digests[label] = line.split("=", 1)[1]
            assert "pinned v0.5.22 unavailable" in clog, (
                f"missing expected shallow fallback warning in {label}"
            )
            c = pj["cells"]
            print(
                f"{label}: sha256={act_sha[:12]}.. pass={pj['pass']} valid={pj['valid']} "
                f"parity={pj['parity_ok']} text_sha={text_digests[label][:12]}.."
            )
            for key in (
                "text:10",
                "wikidata:1",
                "wikidata:2",
                "wikidata:4",
                "wikidata:8",
                "wikidata:10",
                "wikidata:12",
                "wikidata:16",
                "wikidata:20",
            ):
                row = c[key]
                print(
                    f"  {key:11s}: wall={row['wall_ratio']:.4f} [{row['wall_lo95']:.4f}, {row['wall_hi95']:.4f}] "
                    f"cpu={row['cpu_ratio']:.4f} rss={row['rss_ratio']:.4f} ({row['rss_delta_mb']:+.2f} MB)"
                )
            if label == "r2-0cabfed8":
                runs = [
                    json.loads(ln)
                    for ln in tf.extractfile("20261130T183121Z/runs.jsonl")
                    .read()
                    .decode()
                    .splitlines()
                ]
                w4 = [
                    r
                    for r in runs
                    if r["corpus"] == "wikidata" and r["threads"] == 4 and r["arm"] == "mibz2"
                ]
                w8 = [
                    r
                    for r in runs
                    if r["corpus"] == "wikidata" and r["threads"] == 8 and r["arm"] == "mibz2"
                ]
                w20 = [
                    r
                    for r in runs
                    if r["corpus"] == "wikidata" and r["threads"] == 20 and r["arm"] == "mibz2"
                ]
                assert all(r["cpus"] == "0,1,2,3" for r in w4), (
                    "expected pinned 4-core affinity at wikidata:4"
                )
                assert all(
                    "mibz2-2" in r["observed_threads"] and "mibz2-3" not in r["observed_threads"]
                    for r in w4
                )
                med_rss4 = statistics.median(r["rss_kb"] for r in w4) / 1024.0
                med_rss8 = statistics.median(r["rss_kb"] for r in w8) / 1024.0
                med_rss20 = statistics.median(r["rss_kb"] for r in w20) / 1024.0
                med_cpu4 = statistics.median(r["cpu"] for r in w4)
                med_cpu8 = statistics.median(r["cpu"] for r in w8)
                print(
                    f"  r2 wikidata pinned-4T vs 8T/20T: rss={med_rss4:.1f} vs {med_rss8:.1f}/{med_rss20:.1f} MiB "
                    f"({med_rss4 / med_rss8:.2f}x / {med_rss4 / med_rss20:.2f}x); "
                    f"cpu={med_cpu4:.3f} vs {med_cpu8:.3f} s ({med_cpu4 / med_cpu8:.3f}x)"
                )
    assert text_digests["r1-d82e1a34"] != text_digests["r2-0cabfed8"], (
        "text corpus unexpectedly identical across r1/r2"
    )
    par = (ROOT / "src/parallel.rs").read_text()
    assert "4 if plan == Plan::Workers(4) => Some((TRIMMED_AT_FOUR, false))," in par
    print(
        "  master src/parallel.rs confirmed: pinned 4T trim_cell -> (TRIMMED_AT_FOUR, false) [eager]"
    )


def audit_return_bands() -> None:
    """Verify SHA-256 digests, invariants, L2 counts, and touch counts for #1900."""
    print("\n=== 2. Return-bands-balanced (#1900) cold audit ===")
    base = ROOT / "research/permutation-product-probes/return-bands-balanced/data"
    expected = {
        "finite_check.txt": "c7d0546ee3377acabfff8cb21ed3995ff31dcb55a0c0680d33e78dcbeb102f2e",
        "census.tsv": "f95e5bcc355ed3a0c9bd2392819cf289b5768b974035c22168e97b986ce2af5c",
        "summary.txt": "f5b4f8cf6d5b9937455f5d3777e9e794b65df0652bfc671388b77428968d0d11",
    }
    for fn, exp in expected.items():
        act = hashlib.sha256((base / fn).read_bytes()).hexdigest()
        assert act == exp, f"SHA-256 mismatch for {fn}"
    with (base / "census.tsv").open() as fh:
        rows = list(csv.DictReader(fh, delimiter="\t"))
    assert len(rows) == 6896
    prim_ids = sorted({int(r["block"]) for r in rows if r["primary"] == "1"})
    assert len(prim_ids) == 233
    heldout = set(prim_ids[117:])
    assert len(heldout) == 116
    by_key: dict[tuple[str, str], list[dict[str, str]]] = {}
    for r in rows:
        if r["primary"] != "1":
            continue
        if r["d"] != "inf":
            d = int(r["d"])
            assert int(r["b_bal"]) <= int(r["b0"]) + int(r["s0"]) // d
            assert int(r["ff_max"]) <= 2 * d
        by_key.setdefault((r["family"], r["d"]), []).append(r)

    def tot4(fam: str, r: dict[str, str]) -> int:
        if fam == "l_le_16":
            return 4 * int(r["m"]) + int(r["dict_bytes"]) + 4 * int(r["distinct_words"])
        if fam == "all_rows":
            return 16 * int(r["b_bal"])
        return 16 * int(r["b_bal"]) + int(r["dict_bytes"]) + 4 * int(r["distinct_words"])

    for fam, d in [
        ("l_le_16", "inf"),
        ("fbucket_top1", "2"),
        ("fbucket_top1", "4"),
        ("prefix_12pct", "2"),
        ("prefix_12pct", "4"),
        ("all_rows", "1"),
        ("all_rows", "2"),
    ]:
        rlist = by_key[(fam, d)]
        hlist = [r for r in rlist if int(r["block"]) in heldout]
        t4_p = [tot4(fam, r) / 1024.0 for r in rlist]
        t4_h = [tot4(fam, r) / 1024.0 for r in hlist]
        l2_p = sum(x <= 256.0 for x in t4_p)
        l2_h = sum(x <= 256.0 for x in t4_h)
        h_vis = sum(int(r["visits"]) for r in hlist)
        h_ff = sum(int(r["ff_steps"]) for r in hlist)
        h_n = sum(int(r["n"]) for r in hlist)
        print(
            f"  {fam:13s} d={d:3s}: p50={statistics.median(t4_p):5.1f} KiB L2={l2_p:3d}/233 (heldout {l2_h:2d}/116) "
            f"| heldout vis={h_vis / 1e6:6.2f}M touches={(h_vis + h_ff) / 1e6:6.2f}M ({(h_vis + h_ff) / h_n:.3f}/B)"
        )


def audit_band_bipartite_v4() -> None:
    """Verify v4 COLD 4-lane consumer gain against cens+cut phase cost for #1867."""
    print("\n=== 3. BandBipartite v4 (#1867) phase ceiling audit ===")
    data_dir = ROOT / "research/permutation-constructor-probes/band-bipartite-f1a/data"
    # Verify exact cold median rows from heldout_v4_baseline.txt and heldout_v4_native.txt
    for build, fn, exp_ctrl_e, exp_v4_e, exp_v4_cens in [
        ("baseline", "heldout_v4_baseline.txt", 108.40, 99.44, 102.51),
        ("native", "heldout_v4_native.txt", 116.83, 106.42, 117.34),
    ]:
        text = (data_dir / fn).read_text()
        assert "ctrl_fwd_4lane" in text and f"{exp_ctrl_e:.2f}" in text
        assert (
            "v4_B4_lit_only_4l" in text
            and f"{exp_v4_e:.2f}" in text
            and f"{exp_v4_cens:.2f}" in text
        )
        delta_e = exp_ctrl_e - exp_v4_e
        ratio = exp_v4_cens / delta_e
        print(
            f"  {build:8s} COLD 4-lane: ctrl_E={exp_ctrl_e:.2f} ms, v4_E={exp_v4_e:.2f} ms "
            f"(dE={delta_e:.2f} ms), v4 cens+cut={exp_v4_cens:.2f} ms ({ratio:.1f}x dE)"
        )


def main() -> None:
    """Run all synthesis pass 54 cold audits."""
    audit_preflight_bundles()
    audit_return_bands()
    audit_band_bipartite_v4()
    print("\nALL PASS 54 COLD AUDITS PASSED.")


if __name__ == "__main__":
    main()
