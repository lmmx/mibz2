#!/usr/bin/env python3
"""Cold verification for synthesis pass 56 (2026-11-30).

Re-checks primary logs, SHA-256 digests, held-out census totals, v5 constructor
phase bounds, stitched 4-lane emit overhead, release_preflight vs frontier.py
scope mismatch, and returned i9 bundle 485aec45 (segmented-scratch).
"""

from __future__ import annotations

import collections
import csv
import hashlib
import io
import json
import pathlib
import re
import subprocess
import tarfile

REPO = pathlib.Path(__file__).resolve().parents[3]


def sha256_file(path: pathlib.Path) -> str:
    """Return the hex SHA-256 digest of `path`."""
    return hashlib.sha256(path.read_bytes()).hexdigest()


def git(*args: str, binary: bool = False) -> str | bytes:
    """Run a git command in REPO and return stdout."""
    proc = subprocess.run(
        ["git", "-C", str(REPO), *args],
        capture_output=True,
        check=True,
    )
    return proc.stdout if binary else proc.stdout.decode("utf-8")


def parse_v5_log(
    path: pathlib.Path,
) -> tuple[dict[tuple[str, str], dict], dict[tuple[str, str], dict]]:
    """Parse WARM/COLD headline and phase tables from heldout_v5_{native,baseline}.txt."""
    text = path.read_text(encoding="utf-8")
    summary: dict[tuple[str, str], dict] = {}
    phases: dict[tuple[str, str], dict] = {}
    mode: str | None = None
    in_phases = False
    for line in text.splitlines():
        if line.startswith("=== HELDOUT "):
            mode = "WARM" if "[WARM]" in line else "COLD" if "[COLD]" in line else None
            in_phases = False
            continue
        if line.startswith("=== GUARD "):
            mode = None
            in_phases = False
            continue
        if mode is None:
            continue
        if line.startswith("--- Phase breakdown"):
            in_phases = True
            continue
        if not line.strip() or line.startswith("arm "):
            continue
        if not in_phases:
            m = re.match(
                r"^(\S+)\s+([0-9.]+)\s+([0-9.]+)\s+([0-9.]+)\s+\([^)]+\)\s+[+-]?[0-9.]+\s+\(([^)]+)\)\s+([0-9.]+)\s+[0-9.]+%\s+([0-9.]+)\s+([0-9.]+)\s+(\d+)\s+([0-9.]+)",
                line.strip(),
            )
            if m:
                arm = m.group(1)
                c_lo, c_hi = (float(x) for x in m.group(5).split(".."))
                summary[(mode, arm)] = {
                    "C": float(m.group(2)),
                    "E": float(m.group(3)),
                    "CE": float(m.group(4)),
                    "C_min": c_lo,
                    "C_max": c_hi,
                    "vis_M": float(m.group(6)),
                    "rep_KiB": float(m.group(7)),
                    "edg_KiB": float(m.group(8)),
                    "one_use": int(m.group(9)),
                    "pk_KiB": float(m.group(10)),
                }
        else:
            parts = line.split()
            if len(parts) >= 13:
                phases[(mode, parts[0])] = {
                    "a6a": float(parts[1]),
                    "a6b": float(parts[2]),
                    "bsort": float(parts[3]),
                    "cens_cut": float(parts[4]),
                    "dict": float(parts[5]),
                    "rank": float(parts[6]),
                    "qdec": float(parts[7]),
                    "wire": float(parts[8]),
                    "emit": float(parts[9]),
                }
    return summary, phases


def check_v5_and_sparse() -> None:
    """Verify v5 constructor logs, zero-cens+cut floors, 4-lane stitch bias, and sparse k-gram totals."""
    expected_digests = {
        "research/permutation-constructor-probes/band-bipartite-f1a/data/exact_v5.txt": (
            "593fa6743dbaf5c41cb4b22f19ac87943ca2493ba14428dab12e7150fd946f2f"
        ),
        "research/permutation-constructor-probes/band-bipartite-f1a/data/heldout_v5_baseline.txt": (
            "44b7270c52cb56d63b4a1aee8e7f6a22473909d41d0d56c532e9d09abe3231e3"
        ),
        "research/permutation-constructor-probes/band-bipartite-f1a/data/heldout_v5_native.txt": (
            "1d0ccf73d07c2a39effb2b3a725f64506410b69967bc07a6b37770abddff1695"
        ),
        "research/permutation-product-probes/return-bands-sparse-limits/data/finite_check.txt": (
            "352229b2fd979a14f466a0cd52de9ffc3b213110bf616af6064f0754b1f5ff0c"
        ),
        "research/permutation-product-probes/return-bands-sparse-limits/data/census.tsv": (
            "b790817c7480c4d03df20bd05e3462a56ca952f04d880595858d74230b80c9ff"
        ),
        "research/permutation-product-probes/return-bands-sparse-limits/data/summary.txt": (
            "f51a9719d81a09a182d0a30a3e8397cf3163f32be526ea422c1834d7ccf212ed"
        ),
    }
    for rel, digest in expected_digests.items():
        actual = sha256_file(REPO / rel)
        assert actual == digest, f"digest mismatch for {rel}: {actual} != {digest}"
    print(f"OK digests: {len(expected_digests)}/{len(expected_digests)} verified")

    slower_4l_cells = 0
    total_4l_cells = 0
    for label, fname in (
        ("native", "heldout_v5_native.txt"),
        ("baseline", "heldout_v5_baseline.txt"),
    ):
        summ, ph = parse_v5_log(
            REPO / "research/permutation-constructor-probes/band-bipartite-f1a/data" / fname
        )
        ctrl = summ[("COLD", "ctrl_fwd")]
        ctrl4 = summ[("COLD", "ctrl_fwd_4lane")]
        c_ph = ph[("COLD", "ctrl_fwd")]
        for arm, arm4 in (
            ("v5_B4_lit_only", "v5_B4_lit_only_4l"),
            ("v5_B2_compact", "v5_B3_compact_4l"),
        ):
            v = summ[("COLD", arm)]
            v4 = summ[("COLD", arm4)]
            vp = ph[("COLD", arm)]
            # Zero-cens+cut, zero-bsort post-OpenCells floor
            a6_ex = (vp["a6a"] - c_ph["a6a"]) + (vp["a6b"] - c_ph["a6b"])
            wire_ex = vp["wire"] - c_ph["wire"]
            floor_all = a6_ex + vp["dict"] + vp["rank"] + vp["qdec"] + wire_ex
            floor_rw = vp["rank"] + wire_ex
            gain_1l = ctrl["E"] - v["E"]
            gain_4l = ctrl4["E"] - v4["E"]
            assert floor_all > 6.0 * gain_1l
            assert floor_all > 8.0 * gain_4l
            print(
                f"{label:8s} {arm:15s}: C={v['C']:.2f} floor_all={floor_all:.2f}ms "
                f"(rank+wire_ex={floor_rw:.2f}ms) vs gain_1l={gain_1l:.2f}ms "
                f"({floor_all / gain_1l:.2f}x) gain_4l={gain_4l:.2f}ms ({floor_all / gain_4l:.2f}x)"
            )
            for mode in ("WARM", "COLD"):
                total_4l_cells += 1
                if summ[(mode, arm4)]["E"] > summ[(mode, arm)]["E"]:
                    slower_4l_cells += 1
        # Check v4 -> v5 wire trade-off on COLD
        for base_arm in ("B4_lit_only", "B2_compact"):
            d_rank = ph[("COLD", f"v5_{base_arm}")]["rank"] - ph[("COLD", f"v4_{base_arm}")]["rank"]
            d_wire = ph[("COLD", f"v5_{base_arm}")]["wire"] - ph[("COLD", f"v4_{base_arm}")]["wire"]
            assert d_rank < 0 and d_wire > 0
            print(
                f"{label:8s} v4->v5 {base_arm:11s}: d_rank={d_rank:+.2f}ms d_wire={d_wire:+.2f}ms "
                f"net={d_rank + d_wire:+.2f}ms"
            )
    assert slower_4l_cells == 7 and total_4l_cells == 8, (slower_4l_cells, total_4l_cells)
    print(
        f"OK v5 4-lane stitched emit slower than 1-lane in {slower_4l_cells}/{total_4l_cells} held-out cells"
    )

    # Confirm stitched copy exists in open_core.rs emit_fwd_4lane_online
    open_core = (
        REPO / "research/permutation-constructor-probes/band-bipartite-f1a/src/open_core.rs"
    ).read_text(encoding="utf-8")
    assert "out[pos..pos + take].copy_from_slice(&lane_bufs[l][start..start + take])" in open_core

    # Cross-check sparse k-gram held-out totals from census.tsv
    with (
        REPO / "research/permutation-product-probes/return-bands-sparse-limits/data/census.tsv"
    ).open(encoding="utf-8") as f:
        rows = [r for r in csv.DictReader(f, delimiter="\t") if r["held_out"] == "1"]
    by_fd: dict[tuple[str, str], list[dict]] = collections.defaultdict(list)
    for r in rows:
        by_fd[(r["family"], r["d"])].append(r)

    for fam, d in (
        ("l_le_16", "inf"),
        ("top_2gram", "2"),
        ("top_3gram", "2"),
        ("f1a_repair_inl16", "2"),
        ("f1b_repair_unb", "2"),
    ):
        rs = by_fd[(fam, d)]
        assert len(rs) == 116
        r_tot = sum(int(x["r"]) for x in rs)
        m = sum(int(x["m"]) for x in rs)
        b0 = sum(int(x["b0"]) for x in rs)
        bbal = sum(int(x["b_bal"]) for x in rs)
        dict_b = sum(int(x["dict_bytes"]) for x in rs)
        w_dist = sum(int(x["distinct_words"]) for x in rs)
        edge8 = (4 * m + dict_b + 8 * w_dist) / 1e6
        pack12 = (12 * bbal + dict_b + 8 * w_dist) / 1e6
        print(
            f"heldout {fam:17s} d={d:3s}: m={m / 1e6:5.2f}M B0={b0:7d} (B0/r={b0 / r_tot:.4f}, r/B0={r_tot / b0:.2f}) "
            f"edge8={edge8:5.2f}MB pack12={pack12:5.2f}MB"
        )


def check_preflight_scope_mismatch() -> None:
    """Verify c0e9725a..df39b77b changed only .github/ci_scope.py and inspect the scope predicates."""
    decoder_paths = [
        "src",
        "python",
        "Cargo.toml",
        "Cargo.lock",
        "pyproject.toml",
        "build.rs",
        "examples/ab.rs",
        "rust-toolchain.toml",
        ".github/workflows/CI.yml",
        ".github/workflows/deploy.yml",
    ]
    diff_decoder = git("diff", "--name-only", "c0e9725a..df39b77b", "--", *decoder_paths).strip()
    assert diff_decoder == "", f"unexpected decoder diff: {diff_decoder}"
    diff_gh = git("diff", "--name-only", "c0e9725a..df39b77b", "--", ".github/").splitlines()
    assert diff_gh == [".github/ci_scope.py"], f"unexpected .github diff: {diff_gh}"

    rp_text = (REPO / "bench/release_preflight.py").read_text(encoding="utf-8")
    assert (
        "if not is_non_performance_path(p) and _normalize_path(p) not in TRIM_ONLY_PATHS" in rp_text
    )
    assert "def is_worker_cost_path(path: str) -> bool:" in rp_text
    ci_scope = (REPO / ".github/ci_scope.py").read_text(encoding="utf-8")
    assert 'if os.environ.get("GITHUB_REF", "").startswith("refs/tags/"):' in ci_scope
    deploy_yml = (REPO / ".github/workflows/deploy.yml").read_text(encoding="utf-8")
    assert "ci_scope.py" not in deploy_yml
    print(
        "OK preflight scope mismatch: c0e9725a..df39b77b has 0 decoder/build/CI.yml/deploy.yml diffs; only .github/ci_scope.py changed"
    )


def check_bundle_485aec45() -> None:
    """Verify SHA-256 and gate summary of returned physical i9 bundle 485aec45."""
    expected_sha = "da0d4b7dbdb561f5867412b02e8ab8d7e3c6fc2e73f410e396ee86cb8b200d74"
    raw = git("show", "485aec45:segmented-scratch/run-20261130T180042Z.tar.gz", binary=True)
    assert isinstance(raw, bytes)
    actual_sha = hashlib.sha256(raw).hexdigest()
    assert actual_sha == expected_sha, f"485aec45 sha mismatch: {actual_sha}"
    with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
        summary = json.load(tf.extractfile("run-20261130T180042Z/summary.json"))
    assert summary["verdict"] == "STOP"
    failed = [k for k, v in summary["gates"].items() if not v]
    passed = sum(1 for v in summary["gates"].values() if v)
    total = len(summary["gates"])
    assert passed == 36 and total == 37 and failed == ["pattern/1 secondary wall <= 1.050"], (
        passed,
        total,
        failed,
    )
    p1 = summary["cells"]["pattern/1"]["wall_ratio_ci"][0]
    p8 = summary["cells"]["pattern/8"]["wall_ratio_ci"][0]
    t8 = summary["cells"]["text/8"]["wall_ratio_ci"][0]
    t1_rss = summary["cells"]["text/1"]["rss_ratio_ci"][0]
    print(
        f"OK bundle 485aec45 (sha256 {actual_sha[:12]}): {passed}/{total} gates PASS, sole fail pattern/1 "
        f"(wall {p1:.4f} vs pattern/8 {p8:.4f}, text/8 wall {t8:.4f}, text/1 rss {t1_rss:.4f})"
    )


def main() -> None:
    """Run all synthesis pass 56 verification checks."""
    check_v5_and_sparse()
    check_preflight_scope_mismatch()
    check_bundle_485aec45()


if __name__ == "__main__":
    main()
