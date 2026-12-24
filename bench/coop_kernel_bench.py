"""Standing cooperative copied-kernel benchmark driver for the i9 workstation.

Contract: bench/cooperative/LIFECYCLE.md (schema 2 `kernel_bench` plans).
A single standing cooperative recipe (`bench/cooperative/bench-i9-kernel-bench.json`)
takes a frozen `question`, `decision_rule`, and one or more copied-kernel `targets`
(each naming a branch, exact 40-hex pin, standalone crate path, baseline, and list of
variants — adding a variant is one line).

In one short batch (target < 10 minutes on the i9), for each target and build
(`default` and `jcc32`):
  1. builds the unmodified harness in `default` and `jcc32`;
  2. verifies byte/state exactness on all 233 Open Wikidata blocks;
  3. times interleaved, rotated paired medians against the verbatim copy;
  4. reads per-variant hardware counters (cycles, instructions, IPC, branch misses,
     Top-Down L1) via runtime PMU discovery and `perf stat --delay=-1 --control fifo:...`.

Research tooling only: produces no production acceptance verdict.
"""

from __future__ import annotations

import hashlib
import json
import math
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO_ROOT = HERE.parent
if str(HERE) not in sys.path:
    sys.path.insert(0, str(HERE))

from kernel_bench import counters as kb_counters  # noqa: E402
from kernel_bench import dumps as kb_dumps  # noqa: E402

SHA_RE = re.compile(r"^[0-9a-f]{40}$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
ID_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")
ALLOWED_BUILDS = ("default", "jcc32")
ALLOWED_KINDS = ("elim-screen", "spell-screen", "generic")
JCC32_RUSTFLAGS = "-C llvm-args=-x86-branches-within-32B-boundaries"


class KernelBenchError(ValueError):
    pass


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def _target_tracks(target: dict) -> list[dict]:
    """Normalize a target into a list of {id, baseline, variants} tracks."""
    if "tracks" in target:
        return list(target["tracks"])
    return [
        {
            "id": "default",
            "baseline": target["baseline"],
            "variants": list(target["variants"]),
        }
    ]


def validate_kernel_bench(plan: dict) -> list[str]:
    """Return validation errors for a schema-2 `kernel_bench` plan; [] when admissible."""
    errs: list[str] = []
    # Frozen-rule discipline: question and decision_rule must be stated before running.
    for key in ("question", "decision_rule"):
        val = plan.get(key)
        if not isinstance(val, str) or len(val.strip()) < 10:
            errs.append(f"frozen-rule discipline requires a non-empty {key}")

    kb = plan.get("kernel_bench")
    if not isinstance(kb, dict):
        return errs + ["kernel_bench must be an object"]

    builds = kb.get("builds", list(ALLOWED_BUILDS))
    if (
        not isinstance(builds, list)
        or not builds
        or not all(b in ALLOWED_BUILDS for b in builds)
        or len(set(builds)) != len(builds)
    ):
        errs.append(f"kernel_bench.builds must be a non-empty subset of {ALLOWED_BUILDS}")

    corpus = kb.get("corpus")
    if (
        not isinstance(corpus, dict)
        or not isinstance(corpus.get("path"), str)
        or not corpus["path"]
        or not SHA256_RE.match(str(corpus.get("sha256", "")))
    ):
        errs.append("kernel_bench.corpus must declare {path, sha256}")

    exp_blocks = kb.get("expected_open_blocks", kb_dumps.EXPECTED_OPEN_BLOCKS)
    if type(exp_blocks) is not int or exp_blocks < 1:
        errs.append("kernel_bench.expected_open_blocks must be a positive integer")

    cnt = kb.get("counters", {})
    if not isinstance(cnt, dict):
        errs.append("kernel_bench.counters must be an object")
    else:
        if "reps" in cnt and (type(cnt["reps"]) is not int or not 1 <= cnt["reps"] <= 20):
            errs.append("kernel_bench.counters.reps must be an integer in 1..20")
        if "inner_rounds" in cnt and (
            type(cnt["inner_rounds"]) is not int or not 1 <= cnt["inner_rounds"] <= 50
        ):
            errs.append("kernel_bench.counters.inner_rounds must be an integer in 1..50")

    targets = kb.get("targets")
    if not isinstance(targets, list) or not targets:
        errs.append("kernel_bench.targets must be a non-empty list")
        return errs

    seen_ids: set[str] = set()
    for idx, t in enumerate(targets):
        if not isinstance(t, dict):
            errs.append(f"targets[{idx}] must be an object")
            continue
        tid = t.get("id")
        if not isinstance(tid, str) or not ID_RE.match(tid) or tid in seen_ids:
            errs.append(f"targets[{idx}].id must be a unique identifier")
        else:
            seen_ids.add(tid)
        if not isinstance(t.get("branch"), str) or not t["branch"]:
            errs.append(f"targets[{idx}].branch must be non-empty")
        if not SHA_RE.match(str(t.get("pin", ""))):
            errs.append(f"targets[{idx}].pin must be a 40-hex commit SHA")
        if not isinstance(t.get("crate"), str) or not t["crate"] or ".." in Path(t["crate"]).parts:
            errs.append(f"targets[{idx}].crate must be a relative path")
        if t.get("kind") not in ALLOWED_KINDS:
            errs.append(f"targets[{idx}].kind must be one of {ALLOWED_KINDS}")

        has_tracks = "tracks" in t
        has_flat = "variants" in t or "baseline" in t
        if has_tracks == has_flat:
            errs.append(f"targets[{idx}] must declare either (baseline + variants) or tracks")
            continue
        tracks = (
            t["tracks"]
            if has_tracks
            else [{"id": "default", "baseline": t.get("baseline"), "variants": t.get("variants")}]
        )
        if not isinstance(tracks, list) or not tracks:
            errs.append(f"targets[{idx}].tracks must be a non-empty list")
            continue
        seen_tids: set[str] = set()
        for tr in tracks:
            if not isinstance(tr, dict):
                errs.append(f"targets[{idx}] track must be an object")
                continue
            trid = tr.get("id")
            if not isinstance(trid, str) or not trid or trid in seen_tids:
                errs.append(f"targets[{idx}] track id must be unique")
            else:
                seen_tids.add(trid)
            base = tr.get("baseline")
            vs = tr.get("variants")
            if (
                not isinstance(base, str)
                or not base
                or not isinstance(vs, list)
                or len(vs) < 2
                or not all(isinstance(v, str) and v for v in vs)
                or len(set(vs)) != len(vs)
                or base not in vs
            ):
                errs.append(
                    f"targets[{idx}] track {trid!r}: baseline must be in variants (>=2 distinct)"
                )
    return errs


# ------------------------------------------------------------------ counter hook injection

_PERF_CTL_RUST = r"""
struct KbPerfCtl {
    ctl: Option<std::fs::File>,
    ack: Option<std::io::BufReader<std::fs::File>>,
}
impl KbPerfCtl {
    fn open() -> Self {
        if let (Ok(ctl_p), Ok(ack_p)) = (
            std::env::var("KERNEL_BENCH_PERF_CTL"),
            std::env::var("KERNEL_BENCH_PERF_ACK"),
        ) {
            let ctl = std::fs::OpenOptions::new().write(true).open(&ctl_p).expect("open perf ctl fifo");
            let ack = std::io::BufReader::new(std::fs::File::open(&ack_p).expect("open perf ack fifo"));
            Self { ctl: Some(ctl), ack: Some(ack) }
        } else {
            Self { ctl: None, ack: None }
        }
    }
    fn send(&mut self, cmd: &[u8]) {
        use std::io::{BufRead, Write};
        if let (Some(ctl), Some(ack)) = (&mut self.ctl, &mut self.ack) {
            ctl.write_all(cmd).expect("write perf ctl");
            ctl.flush().expect("flush perf ctl");
            let mut line = String::new();
            let _ = ack.read_line(&mut line);
        }
    }
}
"""

_ELIM_COUNTER_HOOK = r"""
    if let Ok(only_arm) = std::env::var("KERNEL_BENCH_COUNTER_ARM") {
        let inner_reps: usize = std::env::var("KERNEL_BENCH_COUNTER_REPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);
        let mut pctl = KbPerfCtl::open();
        let mut arena = Vec::new();
        let mut tape = Vec::new();
        let mut run_one = |blk: &Block| -> usize {
            match only_arm.as_str() {
                "A" => run_a(blk, &mut arena, &mut tape).1,
                "B" => run_b(blk, &mut arena, &mut tape, false).1,
                "Z" => run_b(blk, &mut arena, &mut tape, true).1,
                "L" => run_bx(blk, &mut arena, &mut tape, 2).1,
                "T" => run_bx(blk, &mut arena, &mut tape, 3).1,
                "V1a" => run_v(blk, &mut arena, &mut tape, 7).1,
                "V1" => run_v(blk, &mut arena, &mut tape, 1).1,
                "V2" => run_v(blk, &mut arena, &mut tape, 2).1,
                "V3" => run_v(blk, &mut arena, &mut tape, 3).1,
                "V4" => run_v(blk, &mut arena, &mut tape, 4).1,
                "V5" => run_v(blk, &mut arena, &mut tape, 5).1,
                "V6" => run_v(blk, &mut arena, &mut tape, 6).1,
                other => panic!("unknown elim-screen counter arm {other}"),
            }
        };
        // 1 warmup pass (uncounted)
        let mut acc = 0usize;
        for blk in &blocks { acc += run_one(blk); }
        std::hint::black_box(acc);
        pctl.send(b"enable\n");
        let mut tot = 0usize;
        for _ in 0..inner_reps {
            for blk in &blocks { tot += run_one(blk); }
        }
        pctl.send(b"disable\n");
        std::hint::black_box(tot);
        return;
    }
"""

_SPELL_COUNTER_HOOK = r"""
    if let Ok(only_arm) = std::env::var("KERNEL_BENCH_COUNTER_ARM") {
        let inner_reps: usize = std::env::var("KERNEL_BENCH_COUNTER_REPS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(5);
        let mut pctl = KbPerfCtl::open();
        if only_arm.starts_with('P') {
            let f: fn(&[[u8; INLINE]], &[u8], &[u8], &[u8], &mut [u8]) -> Option<usize> = match only_arm.as_str() {
                "P0" => p0::p0_spell_page,
                "P1" => p1::p1_spell_page,
                "P2" => p2::p2_spell_page,
                "P3" => p3::p3_spell_page,
                "P4" => p4::p4_spell_page,
                "P5" => p5::p5_spell_page,
                "P6" => p6::p6_spell_page,
                "P7" => p7::p7_spell_page,
                other => panic!("unknown spell-screen P arm {other}"),
            };
            let max_p_len = pblocks.iter().map(|b| b.len).max().unwrap_or(0) + 64;
            let mut dst = vec![0u8; max_p_len];
            let mut acc = 0usize;
            for b in &pblocks { acc += run_prog_with(b, &mut dst[..b.len], f); }
            std::hint::black_box(acc);
            pctl.send(b"enable\n");
            let mut tot = 0usize;
            for _ in 0..inner_reps {
                for b in &pblocks { tot += run_prog_with(b, &mut dst[..b.len], f); }
            }
            pctl.send(b"disable\n");
            std::hint::black_box(tot);
            return;
        } else {
            let f: fn(&TourBlock, &mut [u8], &mut [u32]) -> usize = match only_arm.as_str() {
                "T0" => t0::run,
                "T1" => t1::run,
                "T2" => t2::run,
                "T3" => t3::run,
                "T4" => t4::run,
                "T5" => t5::run,
                "T6" => t6::run,
                other => panic!("unknown spell-screen T arm {other}"),
            };
            let max_t_n = tblocks.iter().map(|b| b.n).max().unwrap_or(0) + INLINE + 64;
            let max_links = tblocks.iter().map(|b| b.links_len).max().unwrap_or(0);
            let mut out = vec![0u8; max_t_n];
            let mut links = vec![0u32; max_links];
            let mut acc = 0usize;
            for b in &tblocks { acc += f(b, &mut out[..b.n + INLINE], &mut links); }
            std::hint::black_box(acc);
            pctl.send(b"enable\n");
            let mut tot = 0usize;
            for _ in 0..inner_reps {
                for b in &tblocks { tot += f(b, &mut out[..b.n + INLINE], &mut links); }
            }
            pctl.send(b"disable\n");
            std::hint::black_box(tot);
            return;
        }
    }
"""


def _inject_counter_hook(main_rs: Path, kind: str) -> bool:
    """Inject pure-safe KERNEL_BENCH_COUNTER_ARM dispatch into main.rs (never touches kernels)."""
    txt = main_rs.read_text()
    if "KERNEL_BENCH_COUNTER_ARM" in txt:
        return True
    if kind == "elim-screen":
        anchor = "    let blocks = load(&args[1]);"
        if anchor not in txt:
            return False
        txt = txt.replace(anchor, anchor + "\n" + _ELIM_COUNTER_HOOK, 1) + "\n" + _PERF_CTL_RUST
        main_rs.write_text(txt)
        return True
    if kind == "spell-screen":
        anchor = "    let tblocks = load_tour(tour_path);"
        if anchor not in txt:
            return False
        txt = txt.replace(anchor, anchor + "\n" + _SPELL_COUNTER_HOOK, 1) + "\n" + _PERF_CTL_RUST
        main_rs.write_text(txt)
        return True
    return False


# ------------------------------------------------------------------ build & prepare


def _build_root() -> Path:
    return Path.cwd() / "target" / "kernel-bench-builds"


def _find_release_binary(crate_dir: Path, target_dir: Path, bin_hint: str | None = None) -> Path:
    if bin_hint:
        p = target_dir / "release" / bin_hint
        if p.is_file():
            return p
    cargo_toml = (crate_dir / "Cargo.toml").read_text()
    m = re.search(r'^\s*name\s*=\s*"([^"]+)"', cargo_toml, re.MULTILINE)
    if m:
        p = target_dir / "release" / m.group(1)
        if p.is_file():
            return p
    raise KernelBenchError(f"cannot find built release binary in {target_dir / 'release'}")


def _cargo_build(crate_dir: Path, target_dir: Path, build_name: str, timeout: float = 600) -> Path:
    env = {
        k: v
        for k, v in os.environ.items()
        if k not in ("RUSTFLAGS", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET_DIR")
    }
    env["CARGO_TARGET_DIR"] = str(target_dir)
    if build_name == "jcc32":
        env["RUSTFLAGS"] = JCC32_RUSTFLAGS
    res = subprocess.run(
        ["cargo", "build", "-q", "--release"],
        cwd=crate_dir,
        env=env,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    if res.returncode != 0:
        raise KernelBenchError(
            f"cargo build ({build_name}) failed in {crate_dir}: {res.stderr.strip()[-400:]}"
        )
    return _find_release_binary(crate_dir, target_dir)


def _export_crate_at_pin(
    repo_root: Path, pin: str, branch: str, crate_rel: str, dest: Path
) -> Path:
    """Export the exact crate tree at `pin` via git archive (no worktree lock needed)."""
    kb_dumps._ensure_commit(repo_root, pin, ref_hint=branch)
    if dest.exists():
        shutil.rmtree(dest)
    dest.mkdir(parents=True, exist_ok=True)
    arch = subprocess.run(
        ["git", "archive", pin, crate_rel],
        cwd=repo_root,
        capture_output=True,
        check=False,
    )
    if arch.returncode != 0:
        raise KernelBenchError(
            f"git archive {pin}:{crate_rel} failed: {arch.stderr.decode(errors='replace')}"
        )
    subprocess.run(["tar", "-x", "-C", str(dest)], input=arch.stdout, check=True)
    crate_dir = dest / crate_rel
    if not (crate_dir / "Cargo.toml").is_file():
        raise KernelBenchError(f"{crate_rel}/Cargo.toml missing at {pin}")
    return crate_dir


def prepare_batch(plan: dict, timeout: float = 1800) -> dict:
    """Prepare pinned corpus, cached 233-block dumps, and default + jcc32 binaries."""
    repo_root = Path.cwd().resolve()
    kb = plan["kernel_bench"]
    builds = kb.get("builds", list(ALLOWED_BUILDS))
    exp_blocks = kb.get("expected_open_blocks", kb_dumps.EXPECTED_OPEN_BLOCKS)
    corpus_info = kb["corpus"]
    corpus = kb_dumps.ensure_corpus(repo_root, corpus_info["path"], corpus_info["sha256"])

    kinds = {t["kind"] for t in kb["targets"]}
    dump_meta: dict[str, dict] = {}
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo_root, text=True).strip()
    if "elim-screen" in kinds:
        dump_meta["elim-screen"] = kb_dumps.ensure_elim_dump(
            repo_root, corpus, corpus_info["sha256"], capture_pin=head, expected_blocks=exp_blocks
        )
    if "spell-screen" in kinds:
        dump_meta["spell-screen"] = kb_dumps.ensure_spell_dumps(
            repo_root, corpus, corpus_info["sha256"], capture_pin=head, expected_blocks=exp_blocks
        )

    broot = _build_root()
    broot.mkdir(parents=True, exist_ok=True)
    cnt_cfg = kb.get("counters", {})
    want_counters = cnt_cfg.get("enabled", True)

    manifest: dict = {"corpus": str(corpus), "dumps": dump_meta, "targets": {}}
    for t in kb["targets"]:
        tid = t["id"]
        troot = broot / f"{tid}-{t['pin'][:12]}"
        src_unmod = troot / "src-unmod"
        crate_unmod = _export_crate_at_pin(repo_root, t["pin"], t["branch"], t["crate"], src_unmod)
        bins: dict[str, dict] = {}
        for b in builds:
            td = troot / f"target-{b}"
            exe = _cargo_build(crate_unmod, td, b, timeout=timeout)
            bins[b] = {"unmod": str(exe), "unmod_sha256": sha256_file(exe)}

        if want_counters and t["kind"] == "generic":
            for b in builds:
                bins[b]["counter"] = bins[b]["unmod"]
                bins[b]["counter_sha256"] = bins[b]["unmod_sha256"]
        elif want_counters and t["kind"] in ("elim-screen", "spell-screen"):
            src_cnt = troot / "src-counter"
            crate_cnt = _export_crate_at_pin(repo_root, t["pin"], t["branch"], t["crate"], src_cnt)
            hooked = _inject_counter_hook(crate_cnt / "src" / "main.rs", t["kind"])
            if hooked:
                for b in builds:
                    td_c = troot / f"target-counter-{b}"
                    exe_c = _cargo_build(crate_cnt, td_c, b, timeout=timeout)
                    bins[b]["counter"] = str(exe_c)
                    bins[b]["counter_sha256"] = sha256_file(exe_c)
        manifest["targets"][tid] = bins

    (broot / "manifest.json").write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
    return manifest


# ------------------------------------------------------------------ output parsers


def parse_elim_output(stdout: str, stderr: str, expected_blocks: int) -> dict:
    """Parse icr3-elim-screen stdout/stderr -> exactness + per-arm timing + paired ratios."""
    combined = stderr + "\n" + stdout
    m_ex = re.search(r"exact:\s*(\d+)\s+blocks", combined)
    if not m_ex:
        raise KernelBenchError("elim-screen did not print exactness confirmation")
    n_blocks = int(m_ex.group(1))
    if n_blocks != expected_blocks:
        raise KernelBenchError(
            f"elim-screen exactness checked {n_blocks} blocks, expected {expected_blocks}"
        )

    arms: dict[str, dict] = {}
    paired: dict[str, dict] = {}
    for line in stdout.splitlines():
        line = line.strip()
        if not line or line.startswith("arm\t"):
            continue
        m_p = re.match(
            r"^paired\s+([^/\s]+)/([^:\s]+):\s+min\s+([0-9.]+)\s+median\s+([0-9.]+)\s+max\s+([0-9.]+)$",
            line,
        )
        if m_p:
            arm, base, rmin, rmed, rmax = m_p.groups()
            paired.setdefault(arm, {})[base] = {
                "min": float(rmin),
                "median": float(rmed),
                "max": float(rmax),
            }
            continue
        parts = line.split("\t")
        if len(parts) >= 6:
            arm = parts[0]
            arms[arm] = {
                "median_ms": float(parts[1]),
                "min_ms": float(parts[2]),
                "max_ms": float(parts[3]),
                "ratio_median_vs_baseline": float(parts[4]),
                "ns_per_step": float(parts[5]),
            }
    return {"exact_blocks": n_blocks, "arms": arms, "paired": paired}


def parse_spell_output(stdout: str, stderr: str, expected_blocks: int) -> dict:
    """Parse spell-screen stdout -> Track P and Track T exactness + per-arm timing."""
    tracks_exact: dict[str, int] = {}
    for m in re.finditer(
        r"Track ([PT]) exactness: ALL \d+ arms byte-exact on (\d+)/(\d+) blocks", stdout
    ):
        tr, got, tot = m.group(1), int(m.group(2)), int(m.group(3))
        if got != expected_blocks or tot != expected_blocks:
            raise KernelBenchError(
                f"spell-screen Track {tr} exactness {got}/{tot} != {expected_blocks}"
            )
        tracks_exact[tr] = got
    if set(tracks_exact) != {"P", "T"}:
        raise KernelBenchError(
            f"spell-screen missing Track P/T exactness confirmation: {tracks_exact}"
        )

    tracks: dict[str, dict[str, dict]] = {"P": {}, "T": {}}
    cur_track: str | None = None
    for line in stdout.splitlines():
        line = line.strip()
        if line.startswith("=== Track P"):
            cur_track = "P"
            continue
        if line.startswith("=== Track T"):
            cur_track = "T"
            continue
        if not cur_track or not line or line.startswith("arm\t"):
            continue
        parts = line.split("\t")
        if len(parts) >= 6:
            arm = parts[0]
            tracks[cur_track][arm] = {
                "median_ms": float(parts[1]),
                "gb_s": float(parts[2]),
                "paired_median": float(parts[3]),
                "paired_min": float(parts[4]),
                "paired_max": float(parts[5]),
            }
    return {"exact_blocks": tracks_exact, "tracks": tracks}


# ------------------------------------------------------------------ measurement & verification


def measure_batch(plan: dict, index: int, remaining_seconds: float) -> dict:
    """Run one complete copied-kernel batch (exactness, paired medians, per-variant HW counters)."""
    repo_root = Path.cwd().resolve()
    kb = plan["kernel_bench"]
    builds = kb.get("builds", list(ALLOWED_BUILDS))
    rounds = plan["rounds_per_batch"]
    exp_blocks = kb.get("expected_open_blocks", kb_dumps.EXPECTED_OPEN_BLOCKS)
    cnt_cfg = kb.get("counters", {})
    want_counters = cnt_cfg.get("enabled", True)
    cnt_reps = cnt_cfg.get("reps", 3)
    cnt_inner = cnt_cfg.get("inner_rounds", 5)
    cnt_pin = cnt_cfg.get("pin_cpu", True)

    manifest_path = _build_root() / "manifest.json"
    if not manifest_path.is_file():
        manifest = prepare_batch(plan)
    else:
        manifest = json.loads(manifest_path.read_text())

    pmu_plan = (
        kb_counters.discover_pmu(repo_root)
        if want_counters
        else {
            "available": False,
            "reason": "counters disabled in plan",
        }
    )

    samples: list[dict] = []
    executables: dict[str, str] = {}

    for t in kb["targets"]:
        tid = t["id"]
        kind = t["kind"]
        t_bins = manifest["targets"][tid]
        tracks = _target_tracks(t)

        for b in builds:
            exe = t_bins[b]["unmod"]
            executables[f"{tid}:{b}"] = sha256_file(Path(exe))
            cnt_exe = t_bins[b].get("counter", exe)

            if kind == "elim-screen":
                dump_path = manifest["dumps"]["elim-screen"]["path"]
                tr = tracks[0]
                arms_csv = ",".join(tr["variants"])
                cmd = [exe, dump_path, str(rounds), arms_csv]
                res = subprocess.run(
                    cmd, capture_output=True, text=True, timeout=remaining_seconds, check=False
                )
                if res.returncode != 0:
                    raise KernelBenchError(
                        f"{tid} ({b}) failed ({res.returncode}): {res.stderr.strip()[-400:]}"
                    )
                parsed = parse_elim_output(res.stdout, res.stderr, exp_blocks)
                base_arm = tr["baseline"]

                # Collect per-variant HW counters
                hw_by_arm: dict[str, dict] = {}
                for arm in tr["variants"]:
                    if pmu_plan.get("available"):
                        hw_by_arm[arm] = kb_counters.measure_variant_counters(
                            pmu_plan,
                            [cnt_exe, dump_path, "1", arm],
                            {"KERNEL_BENCH_COUNTER_ARM": arm},
                            reps=cnt_reps,
                            inner_rounds=cnt_inner,
                            pin_cpu=cnt_pin,
                        )
                    else:
                        hw_by_arm[arm] = {"available": False, "reason": pmu_plan.get("reason", "")}

                base_hw = hw_by_arm.get(base_arm, {})
                for arm in tr["variants"]:
                    if arm not in parsed["arms"]:
                        raise KernelBenchError(f"{tid} ({b}): missing timing row for variant {arm}")
                    row = parsed["arms"][arm]
                    p_vs_base = parsed["paired"].get(arm, {}).get(base_arm)
                    if arm == base_arm:
                        p_vs_base = {"min": 1.0, "median": 1.0, "max": 1.0}
                    hw = dict(hw_by_arm[arm])
                    if hw.get("available") and base_hw.get("available"):
                        if hw.get("cycles") and base_hw.get("cycles"):
                            hw["cycles_ratio_vs_baseline"] = round(
                                hw["cycles"] / base_hw["cycles"], 4
                            )
                        if hw.get("instructions") and base_hw.get("instructions"):
                            hw["insns_ratio_vs_baseline"] = round(
                                hw["instructions"] / base_hw["instructions"], 4
                            )
                        if hw.get("ipc") is not None and base_hw.get("ipc") is not None:
                            hw["ipc_delta_vs_baseline"] = round(hw["ipc"] - base_hw["ipc"], 4)
                    samples.append(
                        {
                            "batch": index,
                            "target": tid,
                            "track": tr["id"],
                            "branch": t["branch"],
                            "pin": t["pin"],
                            "build": b,
                            "variant": arm,
                            "baseline": base_arm,
                            "exact_blocks": parsed["exact_blocks"],
                            "rounds": rounds,
                            "median_ms": row["median_ms"],
                            "min_ms": row["min_ms"],
                            "max_ms": row["max_ms"],
                            "ns_per_step": row["ns_per_step"],
                            "paired_vs_baseline": p_vs_base,
                            "counters": hw,
                        }
                    )

            elif kind == "spell-screen":
                prog_path = manifest["dumps"]["spell-screen"]["prog_path"]
                tour_path = manifest["dumps"]["spell-screen"]["tour_path"]
                cmd = [exe, prog_path, tour_path, str(rounds)]
                res = subprocess.run(
                    cmd, capture_output=True, text=True, timeout=remaining_seconds, check=False
                )
                if res.returncode != 0:
                    raise KernelBenchError(
                        f"{tid} ({b}) failed ({res.returncode}): {res.stderr.strip()[-400:]}"
                    )
                parsed = parse_spell_output(res.stdout, res.stderr, exp_blocks)

                for tr in tracks:
                    tr_id = tr["id"]
                    base_arm = tr["baseline"]
                    hw_by_arm = {}
                    for arm in tr["variants"]:
                        if pmu_plan.get("available"):
                            hw_by_arm[arm] = kb_counters.measure_variant_counters(
                                pmu_plan,
                                [cnt_exe, prog_path, tour_path, "1"],
                                {"KERNEL_BENCH_COUNTER_ARM": arm},
                                reps=cnt_reps,
                                inner_rounds=cnt_inner,
                                pin_cpu=cnt_pin,
                            )
                        else:
                            hw_by_arm[arm] = {
                                "available": False,
                                "reason": pmu_plan.get("reason", ""),
                            }
                    base_hw = hw_by_arm.get(base_arm, {})
                    tr_rows = parsed["tracks"].get(tr_id, {})
                    for arm in tr["variants"]:
                        if arm not in tr_rows:
                            raise KernelBenchError(
                                f"{tid} Track {tr_id} ({b}): missing timing row for {arm}"
                            )
                        row = tr_rows[arm]
                        hw = dict(hw_by_arm[arm])
                        if hw.get("available") and base_hw.get("available"):
                            if hw.get("cycles") and base_hw.get("cycles"):
                                hw["cycles_ratio_vs_baseline"] = round(
                                    hw["cycles"] / base_hw["cycles"], 4
                                )
                            if hw.get("instructions") and base_hw.get("instructions"):
                                hw["insns_ratio_vs_baseline"] = round(
                                    hw["instructions"] / base_hw["instructions"], 4
                                )
                            if hw.get("ipc") is not None and base_hw.get("ipc") is not None:
                                hw["ipc_delta_vs_baseline"] = round(hw["ipc"] - base_hw["ipc"], 4)
                        samples.append(
                            {
                                "batch": index,
                                "target": tid,
                                "track": tr_id,
                                "branch": t["branch"],
                                "pin": t["pin"],
                                "build": b,
                                "variant": arm,
                                "baseline": base_arm,
                                "exact_blocks": parsed["exact_blocks"][tr_id],
                                "rounds": rounds,
                                "median_ms": row["median_ms"],
                                "gb_s": row["gb_s"],
                                "paired_vs_baseline": {
                                    "median": row["paired_median"],
                                    "min": row["paired_min"],
                                    "max": row["paired_max"],
                                },
                                "counters": hw,
                            }
                        )
            elif kind == "generic":
                corpus_path = manifest["corpus"]
                for tr in tracks:
                    tr_id = tr["id"]
                    base_arm = tr["baseline"]
                    arms_csv = ",".join(tr["variants"])
                    cmd = [exe, corpus_path, str(rounds), arms_csv]
                    res = subprocess.run(
                        cmd,
                        capture_output=True,
                        text=True,
                        timeout=remaining_seconds,
                        check=False,
                    )
                    if res.returncode != 0:
                        raise KernelBenchError(
                            f"{tid}/{tr_id} ({b}) failed ({res.returncode}): {res.stderr.strip()[-400:]}"
                        )
                    parsed = parse_elim_output(res.stdout, res.stderr, exp_blocks)

                    hw_by_arm: dict[str, dict] = {}
                    for arm in tr["variants"]:
                        if pmu_plan.get("available"):
                            hw_by_arm[arm] = kb_counters.measure_variant_counters(
                                pmu_plan,
                                [cnt_exe, corpus_path, "1", arm],
                                {"KERNEL_BENCH_COUNTER_ARM": arm},
                                reps=cnt_reps,
                                inner_rounds=cnt_inner,
                                pin_cpu=cnt_pin,
                            )
                        else:
                            hw_by_arm[arm] = {
                                "available": False,
                                "reason": pmu_plan.get("reason", ""),
                            }

                    base_hw = hw_by_arm.get(base_arm, {})
                    for arm in tr["variants"]:
                        if arm not in parsed["arms"]:
                            raise KernelBenchError(
                                f"{tid}/{tr_id} ({b}): missing timing row for variant {arm}"
                            )
                        row = parsed["arms"][arm]
                        p_vs_base = parsed["paired"].get(arm, {}).get(base_arm)
                        if arm == base_arm:
                            p_vs_base = {"min": 1.0, "median": 1.0, "max": 1.0}
                        hw = dict(hw_by_arm[arm])
                        if hw.get("available") and base_hw.get("available"):
                            if hw.get("cycles") and base_hw.get("cycles"):
                                hw["cycles_ratio_vs_baseline"] = round(
                                    hw["cycles"] / base_hw["cycles"], 4
                                )
                            if hw.get("instructions") and base_hw.get("instructions"):
                                hw["insns_ratio_vs_baseline"] = round(
                                    hw["instructions"] / base_hw["instructions"], 4
                                )
                            if hw.get("ipc") is not None and base_hw.get("ipc") is not None:
                                hw["ipc_delta_vs_baseline"] = round(hw["ipc"] - base_hw["ipc"], 4)
                        samples.append(
                            {
                                "batch": index,
                                "target": tid,
                                "track": tr_id,
                                "branch": t["branch"],
                                "pin": t["pin"],
                                "build": b,
                                "variant": arm,
                                "baseline": base_arm,
                                "exact_blocks": parsed["exact_blocks"],
                                "rounds": rounds,
                                "median_ms": row["median_ms"],
                                "min_ms": row["min_ms"],
                                "max_ms": row["max_ms"],
                                "ns_per_step": row["ns_per_step"],
                                "paired_vs_baseline": p_vs_base,
                                "counters": hw,
                            }
                        )
            else:
                raise KernelBenchError(f"unsupported target kind {kind!r}")

    machine = {
        "host": platform.node(),
        "kernel": platform.release(),
        "machine": platform.machine(),
        "affinity": sorted(os.sched_getaffinity(0)),
        "corpus": kb["corpus"],
        "dumps": manifest["dumps"],
        "executables": executables,
        "pmu": {
            "available": pmu_plan.get("available", False),
            "reason": pmu_plan.get("reason", ""),
            "perf_event_paranoid": pmu_plan.get("perf_event_paranoid"),
            "perf_version": pmu_plan.get("perf_version"),
            "hybrid": pmu_plan.get("hybrid", False),
            "pmus": pmu_plan.get("pmus", []),
            "passes": [p["name"] for p in pmu_plan.get("passes", [])],
            "unavailable": pmu_plan.get("unavailable", []),
        },
    }
    return {"samples": samples, "machine": machine}


def verify_grid(plan: dict, batch_records: list[dict]) -> list[dict]:
    """Verify every registered (batch, target, track, build, variant) cell is exact and finite."""
    kb = plan["kernel_bench"]
    builds = kb.get("builds", list(ALLOWED_BUILDS))
    exp_blocks = kb.get("expected_open_blocks", kb_dumps.EXPECTED_OPEN_BLOCKS)
    if len(batch_records) != plan["batches"]:
        raise KernelBenchError(f"expected {plan['batches']} batch(es), got {len(batch_records)}")

    expected_keys = []
    for bi in range(plan["batches"]):
        for t in kb["targets"]:
            for b in builds:
                for tr in _target_tracks(t):
                    for arm in tr["variants"]:
                        expected_keys.append((bi, t["id"], tr["id"], b, arm))

    all_samples = []
    base_machine = None
    for bi, rec in enumerate(batch_records):
        if rec.get("index") != bi:
            raise KernelBenchError(f"batch index mismatch: {rec.get('index')} != {bi}")
        m = rec.get("machine") or {}
        if base_machine is None:
            base_machine = m
        else:
            for k in ("host", "kernel", "machine", "executables", "corpus"):
                if m.get(k) != base_machine.get(k):
                    raise KernelBenchError(f"batch {bi} regime mismatch on {k}")
        for s in rec.get("samples", []):
            if s.get("exact_blocks") != exp_blocks:
                raise KernelBenchError(
                    f"exactness failure on {s.get('target')}/{s.get('variant')}: "
                    f"{s.get('exact_blocks')} != {exp_blocks}"
                )
            med = s.get("median_ms")
            if not isinstance(med, (int, float)) or not math.isfinite(med) or med <= 0:
                raise KernelBenchError(f"invalid median_ms on {s.get('target')}/{s.get('variant')}")
            all_samples.append(s)

    got_keys = [
        (s["batch"], s["target"], s["track"], s["build"], s["variant"]) for s in all_samples
    ]
    if got_keys != expected_keys:
        raise KernelBenchError(
            f"grid cell mismatch: got {len(got_keys)} cells, expected {len(expected_keys)}"
        )
    return all_samples
