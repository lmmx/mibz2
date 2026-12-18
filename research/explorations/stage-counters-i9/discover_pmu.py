#!/usr/bin/env python3
"""Runtime PMU and event discovery for bench-stage-counters-i9.

Discovers available CPU core PMUs and hardware/top-down L1+L2 events strictly from
what the kernel (/sys/bus/event_source/devices/) and `perf list` advertise at run
time. Never inspects CPU model names or selects routes by CPU identity.

Outputs:
  - JSON plan (--json-out): full provenance, PMU list, probed passes, unavailable list
  - TSV plan  (--tsv-out):  simple dependency-free table read by stage_perf.rs
"""

from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


def parse_cpulist(spec: str) -> list[int]:
    """Parse a Linux cpulist string such as '0-3,8-11' into sorted CPU indices."""
    cpus: list[int] = []
    for part in spec.strip().split(","):
        part = part.strip()
        if not part:
            continue
        if "-" in part:
            lo_s, hi_s = part.split("-", 1)
            cpus.extend(range(int(lo_s), int(hi_s) + 1))
        else:
            cpus.append(int(part))
    return sorted(set(cpus))


def read_text(path: Path) -> str | None:
    """Read and strip a sysfs/proc text file, returning None if unreadable."""
    try:
        return path.read_text().strip()
    except OSError:
        return None


def parse_format_dir(fmt_dir: Path) -> dict[str, list[tuple[str, int, int]]]:
    """Parse /sys/bus/event_source/devices/<pmu>/format/* into field bit-ranges."""
    fields: dict[str, list[tuple[str, int, int]]] = {}
    if not fmt_dir.is_dir():
        return fields
    for entry in sorted(fmt_dir.iterdir()):
        text = read_text(entry)
        if not text:
            continue
        ranges: list[tuple[str, int, int]] = []
        for token in text.split(","):
            token = token.strip()
            if ":" not in token:
                continue
            reg, bits = token.split(":", 1)
            for br in bits.split(","):
                if "-" in br:
                    lo_s, hi_s = br.split("-", 1)
                    ranges.append((reg, int(lo_s), int(hi_s)))
                else:
                    b = int(br)
                    ranges.append((reg, b, b))
        if ranges:
            fields[entry.name] = ranges
    return fields


def encode_terms(
    terms_str: str, fmt: dict[str, list[tuple[str, int, int]]]
) -> tuple[int, int] | None:
    """Encode a sysfs event string like 'event=0x3c,umask=0x00,cmask=1' into (config, config1)."""
    config = 0
    config1 = 0
    found_any = False
    for tok in terms_str.strip().split(","):
        tok = tok.strip()
        if not tok:
            continue
        if "=" in tok:
            key, val_s = tok.split("=", 1)
            key = key.strip()
            val = int(val_s.strip(), 0)
        else:
            key = tok
            val = 1
        if key not in fmt:
            # Handle common standard fallback bit positions only if format is missing.
            if key == "event":
                ranges = [("config", 0, 7)]
            elif key == "umask":
                ranges = [("config", 8, 15)]
            elif key == "cmask":
                ranges = [("config", 24, 31)]
            elif key == "inv":
                ranges = [("config", 23, 23)]
            elif key == "edge":
                ranges = [("config", 18, 18)]
            elif key == "any":
                ranges = [("config", 21, 21)]
            else:
                return None
        else:
            ranges = fmt[key]
        found_any = True
        bit_pos = 0
        for reg, lo, hi in ranges:
            width = hi - lo + 1
            mask = (1 << width) - 1
            chunk = (val >> bit_pos) & mask
            bit_pos += width
            if reg == "config":
                config |= chunk << lo
            elif reg == "config1":
                config1 |= chunk << lo
            else:
                return None
    return (config, config1) if found_any else None


def read_pmu_events(pmu_dir: Path, fmt: dict[str, list[tuple[str, int, int]]]) -> dict[str, dict]:
    """Read /sys/bus/event_source/devices/<pmu>/events/* with optional .scale."""
    ev_dir = pmu_dir / "events"
    events: dict[str, dict] = {}
    if not ev_dir.is_dir():
        return events
    for entry in sorted(ev_dir.iterdir()):
        if entry.name.endswith((".scale", ".unit", ".per-pkg", ".snapshot")):
            continue
        raw = read_text(entry)
        if not raw:
            continue
        enc = encode_terms(raw, fmt)
        if enc is None:
            continue
        scale_s = read_text(ev_dir / f"{entry.name}.scale")
        scale = 1.0
        if scale_s:
            try:
                scale = float(scale_s)
            except ValueError:
                scale = 1.0
        events[entry.name] = {
            "raw": raw,
            "config": enc[0],
            "config1": enc[1],
            "scale": scale,
        }
    return events


def discover_sysfs_pmus(sysfs_root: Path) -> list[dict]:
    """Discover core CPU PMUs: cpu_core + cpu_atom if hybrid, else cpu."""
    dev_root = sysfs_root / "bus/event_source/devices"
    online_text = read_text(sysfs_root / "devices/system/cpu/online")
    online_cpus = parse_cpulist(online_text) if online_text else []

    candidates: list[str] = []
    if (dev_root / "cpu_core").is_dir() or (dev_root / "cpu_atom").is_dir():
        for name in ("cpu_core", "cpu_atom"):
            if (dev_root / name).is_dir():
                candidates.append(name)
    elif (dev_root / "cpu").is_dir():
        candidates.append("cpu")

    pmus: list[dict] = []
    for name in candidates:
        pdir = dev_root / name
        type_s = read_text(pdir / "type")
        if not type_s:
            continue
        try:
            pmu_type = int(type_s)
        except ValueError:
            continue
        cpus_s = read_text(pdir / "cpus")
        cpus = parse_cpulist(cpus_s) if cpus_s else list(online_cpus)
        fmt = parse_format_dir(pdir / "format")
        events = read_pmu_events(pdir, fmt)
        rdpmc_s = read_text(pdir / "rdpmc")
        pmus.append(
            {
                "name": name,
                "type": pmu_type,
                "cpus": cpus,
                "rdpmc": rdpmc_s,
                "format": fmt,
                "events": events,
            }
        )
    return pmus


def query_perf_list_encodings(perf_bin: str) -> dict[tuple[str, str], str]:
    """Query `perf list -j` (or `--details` fallback) for (pmu, event_name) -> raw encoding."""
    out: dict[tuple[str, str], str] = {}
    if not perf_bin:
        return out

    # Try JSON output first (perf 6.x+).
    try:
        p = subprocess.run(
            [perf_bin, "list", "-j"],
            capture_output=True,
            text=True,
            timeout=20,
            check=False,
        )
        if p.returncode == 0 and p.stdout.strip().startswith("["):
            items = json.loads(p.stdout)
            for item in items:
                if not isinstance(item, dict):
                    continue
                ev_name = (item.get("EventName") or "").strip().lower()
                pmu = (item.get("Unit") or item.get("PMU") or "").strip()
                enc = (item.get("Encoding") or "").strip()
                if not ev_name or not enc:
                    continue
                # Encoding often looks like "cpu/event=0xa3,umask=0x4,cmask=0x4/"
                m = re.match(r"^([A-Za-z0-9_.-]+)/([^/]+)/$", enc)
                if m:
                    enc_pmu, terms = m.group(1), m.group(2)
                    out[(enc_pmu, ev_name)] = terms
                    if pmu and pmu != enc_pmu:
                        out[(pmu, ev_name)] = terms
                elif pmu:
                    out[(pmu, ev_name)] = enc
                else:
                    out[("", ev_name)] = enc
            if out:
                return out
    except (OSError, subprocess.SubprocessError, ValueError):
        pass

    # Fallback: parse `perf list --details` text lines.
    try:
        p = subprocess.run(
            [perf_bin, "list", "--details"],
            capture_output=True,
            text=True,
            timeout=20,
            check=False,
        )
        if p.returncode == 0:
            cur_name: str | None = None
            for line in p.stdout.splitlines():
                m_ev = re.match(r"^\s{2}([a-z0-9_.-]+)(?:\s+OR\s+[^\[]+)?\s+\[", line)
                if m_ev:
                    cur_name = m_ev.group(1).lower()
                    continue
                if cur_name:
                    m_enc = re.search(
                        r"([A-Za-z0-9_.-]+)/((?:event|umask|cmask|inv|edge)[^/\s]+)/", line
                    )
                    if m_enc:
                        out[(m_enc.group(1), cur_name)] = m_enc.group(2)
    except (OSError, subprocess.SubprocessError):
        pass

    return out


def parse_perf_stat_csv(text: str) -> dict[str, tuple[float | None, float, str]]:
    """Parse `perf stat -x,` output lines into {event_name: (value, enabled_pct, raw_val)}."""
    parsed: dict[str, tuple[float | None, float, str]] = {}
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        fields = line.split(",")
        if len(fields) > 2 and "/" in fields[2] and not fields[2].endswith("/"):
            end = next((i for i in range(3, len(fields)) if fields[i].endswith("/")), None)
            if end is not None:
                fields = fields[:2] + [",".join(fields[2 : end + 1])] + fields[end + 1 :]
        if len(fields) < 5:
            continue
        raw_val, ev = fields[0].strip(), fields[2].strip()
        pct_s = fields[4].strip()
        try:
            pct = float(pct_s) if pct_s else 100.0
        except ValueError:
            pct = 0.0
        try:
            val: float | None = float(raw_val)
        except ValueError:
            val = None
        parsed[ev] = (val, pct, raw_val)
    return parsed


def probe_perf_group(
    perf_bin: str,
    event_specs: list[str],
    pin_cpu: int | None,
    use_group_braces: bool = False,
) -> tuple[bool, str]:
    """Probe a set of perf events on a short workload; returns (ok, reason)."""
    if not perf_bin:
        return False, "perf binary not found"
    spec = ",".join(event_specs)
    if use_group_braces:
        spec = "{" + spec + "}"
    workload = [sys.executable, "-c", "sum(range(200000))"]
    if pin_cpu is not None and shutil.which("taskset"):
        workload = ["taskset", "-c", str(pin_cpu), *workload]
    with tempfile.NamedTemporaryFile("r", suffix=".csv") as tf:
        cmd = [perf_bin, "stat", "-x,", "-e", spec, "-o", tf.name, "--", *workload]
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=15, check=False)
        except (OSError, subprocess.SubprocessError) as exc:
            return False, f"perf probe failed to launch: {exc}"
        if p.returncode != 0:
            err = (p.stderr.strip().splitlines() or ["nonzero exit"])[-1][:200]
            return False, f"perf stat rc={p.returncode}: {err}"
        csv_text = Path(tf.name).read_text()
    parsed = parse_perf_stat_csv(csv_text)
    if not parsed:
        return False, "perf stat produced no counter rows"
    for ev, (val, pct, raw_val) in parsed.items():
        if val is None:
            return False, f"event {ev} reported {raw_val}"
        if pct < 99.0:
            return False, f"event {ev} multiplexed ({pct:.1f}% enabled)"
    return True, "ok"


def resolve_pmu_event(
    pmu: dict,
    sysfs_names: list[str],
    perf_list_map: dict[tuple[str, str], str],
    perf_list_names: list[str],
    label: str,
    hw_fallback: tuple[int, str] | None = None,
) -> dict | None:
    """Resolve one event on `pmu` from sysfs events/, perf list, or PERF_TYPE_HARDWARE fallback."""
    pmu_name = pmu["name"]
    pmu_type = pmu["type"]
    fmt = pmu["format"]

    for name in sysfs_names:
        if name in pmu["events"]:
            ev = pmu["events"][name]
            return {
                "label": label,
                "pmu": pmu_name,
                "source": f"sysfs:{pmu_name}/events/{name}",
                "perf_event": f"{pmu_name}/{name}/",
                "type": pmu_type,
                "config": ev["config"],
                "config1": ev["config1"],
                "scale": ev["scale"],
            }

    for name in perf_list_names:
        key = name.lower()
        terms = perf_list_map.get((pmu_name, key)) or perf_list_map.get(("", key))
        if terms:
            enc = encode_terms(terms, fmt)
            if enc is not None:
                return {
                    "label": label,
                    "pmu": pmu_name,
                    "source": f"perf-list:{pmu_name}/{key}",
                    "perf_event": f"{pmu_name}/{terms},name={label}/",
                    "type": pmu_type,
                    "config": enc[0],
                    "config1": enc[1],
                    "scale": 1.0,
                }

    if hw_fallback is not None and pmu_name == "cpu":
        hw_cfg, perf_name = hw_fallback
        return {
            "label": label,
            "pmu": pmu_name,
            "source": f"hw-generic:{perf_name}",
            "perf_event": perf_name,
            "type": 0,  # PERF_TYPE_HARDWARE
            "config": hw_cfg,
            "config1": 0,
            "scale": 1.0,
        }

    return None


def build_plan(
    sysfs_root: Path,
    paranoid_path: Path,
    perf_bin: str | None,
    probe_fn=probe_perf_group,
    perf_list_fn=query_perf_list_encodings,
) -> dict:
    """Discover PMUs and build the verified measurement plan."""
    paranoid_raw = read_text(paranoid_path)
    paranoid: int | str = "unknown"
    if paranoid_raw is not None:
        try:
            paranoid = int(paranoid_raw)
        except ValueError:
            paranoid = paranoid_raw

    perf_version = "missing"
    if perf_bin:
        try:
            vp = subprocess.run(
                [perf_bin, "--version"],
                capture_output=True,
                text=True,
                timeout=10,
                check=False,
            )
            if vp.returncode == 0:
                perf_version = vp.stdout.strip()
        except (OSError, subprocess.SubprocessError):
            perf_version = "error"

    pmus = discover_sysfs_pmus(sysfs_root)
    unavailable: list[dict] = []

    if not pmus:
        unavailable.append(
            {
                "scope": "pmu",
                "name": "cpu/cpu_core/cpu_atom",
                "reason": "no CPU PMU advertised under /sys/bus/event_source/devices/",
            }
        )

    if isinstance(paranoid, int) and paranoid > 1:
        unavailable.append(
            {
                "scope": "kernel",
                "name": "perf_event_paranoid",
                "reason": f"kernel.perf_event_paranoid={paranoid} (> 1 blocks unprivileged hardware counters)",
            }
        )
    elif paranoid == "unknown":
        unavailable.append(
            {
                "scope": "kernel",
                "name": "perf_event_paranoid",
                "reason": "cannot read /proc/sys/kernel/perf_event_paranoid",
            }
        )

    if not perf_bin:
        unavailable.append(
            {
                "scope": "tool",
                "name": "perf",
                "reason": "perf binary not found on PATH",
            }
        )

    perf_list_map = perf_list_fn(perf_bin) if (perf_bin and pmus) else {}
    can_probe = bool(perf_bin and pmus and (not isinstance(paranoid, int) or paranoid <= 1))

    passes: list[dict] = []
    topdown_modes: dict[str, str] = {}

    def add_pass(
        pass_name: str,
        description: str,
        per_pmu_candidates: dict[str, tuple[list[dict], bool]],
    ) -> None:
        """Probe each PMU's event list and record the pass if at least one PMU succeeds."""
        verified_per_pmu: dict[str, list[dict]] = {}
        for pmu in pmus:
            pname = pmu["name"]
            cand_entry = per_pmu_candidates.get(pname)
            if not cand_entry:
                continue
            evs, use_braces = cand_entry
            if not evs:
                continue
            if not can_probe:
                unavailable.append(
                    {
                        "scope": pass_name,
                        "pmu": pname,
                        "events": [e["label"] for e in evs],
                        "reason": "cannot probe hardware counters (perf missing or perf_event_paranoid > 1)",
                    }
                )
                continue
            pin_cpu = pmu["cpus"][0] if pmu["cpus"] else None
            ok, reason = probe_fn(
                perf_bin, [e["perf_event"] for e in evs], pin_cpu, use_group_braces=use_braces
            )
            if ok:
                verified_per_pmu[pname] = evs
            else:
                # Try probing individually for optional L2 passes so one missing event
                # does not discard the remaining available counters.
                if pass_name.startswith("td_l2") and not use_braces and len(evs) > 1:
                    kept = [evs[0]]  # cycles reference
                    for ev in evs[1:]:
                        ok_i, reason_i = probe_fn(
                            perf_bin, [evs[0]["perf_event"], ev["perf_event"]], pin_cpu, False
                        )
                        if ok_i:
                            kept.append(ev)
                        else:
                            unavailable.append(
                                {
                                    "scope": pass_name,
                                    "pmu": pname,
                                    "events": [ev["label"]],
                                    "reason": reason_i,
                                }
                            )
                    if len(kept) > 1:
                        ok_k, reason_k = probe_fn(
                            perf_bin, [e["perf_event"] for e in kept], pin_cpu, False
                        )
                        if ok_k:
                            verified_per_pmu[pname] = kept
                            continue
                        reason = reason_k
                unavailable.append(
                    {
                        "scope": pass_name,
                        "pmu": pname,
                        "events": [e["label"] for e in evs],
                        "reason": reason,
                    }
                )
        if verified_per_pmu:
            passes.append(
                {
                    "name": pass_name,
                    "description": description,
                    "per_pmu": verified_per_pmu,
                }
            )

    # 1. Core pass: cycles, instructions, branches, branch-misses.
    core_cands: dict[str, tuple[list[dict], bool]] = {}
    for pmu in pmus:
        pname = pmu["name"]
        evs = []
        for label, sysfs_names, pl_names, hw_fb in [
            ("cycles", ["cpu-cycles", "cycles"], ["cpu-cycles"], (0, "cycles")),
            ("instructions", ["instructions"], ["instructions"], (1, "instructions")),
            (
                "branches",
                ["branch-instructions", "branches"],
                ["branch-instructions"],
                (4, "branches"),
            ),
            ("branch_misses", ["branch-misses"], ["branch-misses"], (5, "branch-misses")),
        ]:
            ev = resolve_pmu_event(pmu, sysfs_names, perf_list_map, pl_names, label, hw_fb)
            if ev is not None:
                evs.append(ev)
            else:
                unavailable.append(
                    {
                        "scope": "core",
                        "pmu": pname,
                        "events": [label],
                        "reason": "event not advertised by PMU",
                    }
                )
        if evs:
            core_cands[pname] = (evs, False)
    add_pass(
        "core", "Core hardware counters: cycles, instructions, branches, branch-misses", core_cands
    )

    # 2. Top-Down Level 1 (auto-detected per PMU: perf_metrics vs sysfs_skl).
    td_l1_metrics: dict[str, tuple[list[dict], bool]] = {}
    td_l1a_skl: dict[str, tuple[list[dict], bool]] = {}
    td_l1b_skl: dict[str, tuple[list[dict], bool]] = {}
    td_l2_metrics: dict[str, tuple[list[dict], bool]] = {}
    td_l2_be: dict[str, tuple[list[dict], bool]] = {}
    td_l2_fe_bs: dict[str, tuple[list[dict], bool]] = {}

    for pmu in pmus:
        pname = pmu["name"]
        sys_ev = pmu["events"]

        # Mode A: PERF_METRICS (slots leader + topdown-retiring/bad-spec/fe-bound/be-bound)
        if "slots" in sys_ev and "topdown-retiring" in sys_ev:
            l1_evs = []
            for label, sname in [
                ("slots", "slots"),
                ("topdown_retiring", "topdown-retiring"),
                ("topdown_bad_spec", "topdown-bad-spec"),
                ("topdown_fe_bound", "topdown-fe-bound"),
                ("topdown_be_bound", "topdown-be-bound"),
            ]:
                ev = resolve_pmu_event(pmu, [sname], perf_list_map, [sname], label)
                if ev is not None:
                    l1_evs.append(ev)
            if len(l1_evs) == 5:
                td_l1_metrics[pname] = (l1_evs, True)
                topdown_modes[pname] = "perf_metrics"
            # L2 PERF_METRICS if advertised
            l2_names = [
                ("topdown_heavy_ops", "topdown-heavy-ops"),
                ("topdown_br_mispredict", "topdown-br-mispredict"),
                ("topdown_fetch_lat", "topdown-fetch-lat"),
                ("topdown_mem_bound", "topdown-mem-bound"),
            ]
            l2_evs = [resolve_pmu_event(pmu, ["slots"], perf_list_map, ["slots"], "slots")]
            for label, sname in l2_names:
                ev = resolve_pmu_event(pmu, [sname], perf_list_map, [sname], label)
                if ev is not None:
                    l2_evs.append(ev)
                else:
                    unavailable.append(
                        {
                            "scope": "td_l2",
                            "pmu": pname,
                            "events": [label],
                            "reason": f"{sname} not advertised by {pname}",
                        }
                    )
            l2_evs = [e for e in l2_evs if e is not None]
            if len(l2_evs) > 1:
                td_l2_metrics[pname] = (l2_evs, True)

        # Mode B: sysfs topdown-* events (topdown-total-slots + retired/issued/fetch/recovery)
        elif "topdown-total-slots" in sys_ev and "topdown-slots-retired" in sys_ev:
            a_evs = []
            for label, sname in [
                ("topdown_total_slots", "topdown-total-slots"),
                ("topdown_slots_retired", "topdown-slots-retired"),
                ("topdown_fetch_bubbles", "topdown-fetch-bubbles"),
            ]:
                ev = resolve_pmu_event(pmu, [sname], perf_list_map, [sname], label)
                if ev is not None:
                    a_evs.append(ev)
            b_evs = []
            for label, sname in [
                ("topdown_total_slots", "topdown-total-slots"),
                ("topdown_slots_issued", "topdown-slots-issued"),
                ("topdown_recovery_bubbles", "topdown-recovery-bubbles"),
            ]:
                ev = resolve_pmu_event(pmu, [sname], perf_list_map, [sname], label)
                if ev is not None:
                    b_evs.append(ev)
            if len(a_evs) == 3 and len(b_evs) == 3:
                td_l1a_skl[pname] = (a_evs, False)
                td_l1b_skl[pname] = (b_evs, False)
                topdown_modes[pname] = "sysfs_skl"
            else:
                topdown_modes[pname] = "unavailable"
                unavailable.append(
                    {
                        "scope": "td_l1",
                        "pmu": pname,
                        "events": ["topdown-l1"],
                        "reason": "incomplete sysfs topdown-* event set",
                    }
                )
        # Mode C: direct topdown-* without slots leader (e.g. secondary/atom core PMU)
        elif "topdown-retiring" in sys_ev:
            cyc = resolve_pmu_event(
                pmu, ["cpu-cycles", "cycles"], perf_list_map, ["cpu-cycles"], "cycles"
            )
            a_evs = [
                e
                for e in [
                    cyc,
                    resolve_pmu_event(
                        pmu,
                        ["topdown-retiring"],
                        perf_list_map,
                        ["topdown-retiring"],
                        "topdown_retiring",
                    ),
                    resolve_pmu_event(
                        pmu,
                        ["topdown-fe-bound"],
                        perf_list_map,
                        ["topdown-fe-bound"],
                        "topdown_fe_bound",
                    ),
                ]
                if e is not None
            ]
            b_evs = [
                e
                for e in [
                    cyc,
                    resolve_pmu_event(
                        pmu,
                        ["topdown-bad-spec"],
                        perf_list_map,
                        ["topdown-bad-spec"],
                        "topdown_bad_spec",
                    ),
                    resolve_pmu_event(
                        pmu,
                        ["topdown-be-bound"],
                        perf_list_map,
                        ["topdown-be-bound"],
                        "topdown_be_bound",
                    ),
                ]
                if e is not None
            ]
            if len(a_evs) == 3 and len(b_evs) == 3:
                td_l1a_skl[pname] = (a_evs, False)
                td_l1b_skl[pname] = (b_evs, False)
                topdown_modes[pname] = "direct_slots"
            else:
                topdown_modes[pname] = "unavailable"
                unavailable.append(
                    {
                        "scope": "td_l1",
                        "pmu": pname,
                        "events": ["topdown-l1"],
                        "reason": f"incomplete topdown-* event set on {pname}",
                    }
                )
        else:
            topdown_modes[pname] = "unavailable"
            unavailable.append(
                {
                    "scope": "td_l1",
                    "pmu": pname,
                    "events": ["topdown-l1"],
                    "reason": f"no topdown-* events advertised under /sys/bus/event_source/devices/{pname}/events/",
                }
            )

        # Programmable Top-Down L2 events advertised via perf list.
        if pname not in td_l2_metrics:
            cyc = resolve_pmu_event(
                pmu,
                ["cpu-cycles", "cycles"],
                perf_list_map,
                ["cpu-cycles"],
                "cycles",
                (0, "cycles"),
            )
            if cyc is not None:
                be_evs = [cyc]
                for label, pl_names in [
                    ("stalls_total", ["cycle_activity.stalls_total"]),
                    ("stalls_mem_any", ["cycle_activity.stalls_mem_any"]),
                    ("stalls_l3_miss", ["cycle_activity.stalls_l3_miss"]),
                ]:
                    ev = resolve_pmu_event(pmu, [], perf_list_map, pl_names, label)
                    if ev is not None:
                        be_evs.append(ev)
                    else:
                        unavailable.append(
                            {
                                "scope": "td_l2_be",
                                "pmu": pname,
                                "events": [label],
                                "reason": f"{pl_names[0]} not advertised by perf list on {pname}",
                            }
                        )
                if len(be_evs) > 1:
                    td_l2_be[pname] = (be_evs, False)

                fe_bs_evs = [cyc]
                for label, pl_names in [
                    (
                        "fe_lat_zero_uops",
                        ["idq_uops_not_delivered.cycles_0_uops_deliv.core"],
                    ),
                    (
                        "br_misp_all",
                        ["br_misp_retired.all_branches", "br_misp_retired.all_branches_pebs"],
                    ),
                    ("machine_clears", ["machine_clears.count"]),
                ]:
                    ev = resolve_pmu_event(pmu, [], perf_list_map, pl_names, label)
                    if ev is not None:
                        fe_bs_evs.append(ev)
                    else:
                        unavailable.append(
                            {
                                "scope": "td_l2_fe_bs",
                                "pmu": pname,
                                "events": [label],
                                "reason": f"{pl_names[0]} not advertised by perf list on {pname}",
                            }
                        )
                if len(fe_bs_evs) > 1:
                    td_l2_fe_bs[pname] = (fe_bs_evs, False)

    add_pass("td_l1", "Top-Down Level 1 (PERF_METRICS slots group)", td_l1_metrics)
    add_pass("td_l1a", "Top-Down Level 1a (total slots, retiring, frontend)", td_l1a_skl)
    add_pass("td_l1b", "Top-Down Level 1b (total slots, issued, recovery/backend)", td_l1b_skl)
    add_pass("td_l2", "Top-Down Level 2 (PERF_METRICS L2 group)", td_l2_metrics)
    add_pass(
        "td_l2_be", "Top-Down Level 2 Backend (stall breakdown: total, mem, L3 miss)", td_l2_be
    )
    add_pass(
        "td_l2_fe_bs",
        "Top-Down Level 2 Frontend/Bad-Spec (fetch latency, branch misp, clears)",
        td_l2_fe_bs,
    )

    # Always record hybrid status truthfully without checking model names.
    pmu_names = [p["name"] for p in pmus]
    is_hybrid = "cpu_core" in pmu_names or "cpu_atom" in pmu_names

    return {
        "perf_event_paranoid": paranoid,
        "perf_version": perf_version,
        "hybrid_pmus": is_hybrid,
        "pmus": [
            {
                "name": p["name"],
                "type": p["type"],
                "cpus": p["cpus"],
                "rdpmc": p["rdpmc"],
                "advertised_sysfs_events": sorted(p["events"].keys()),
                "topdown_mode": topdown_modes.get(p["name"], "unavailable"),
            }
            for p in pmus
        ],
        "passes": passes,
        "unavailable": unavailable,
    }


def write_tsv_plan(plan: dict, path: Path) -> None:
    """Write a simple line-oriented TSV plan for stage_perf.rs (zero JSON parser needed)."""
    lines: list[str] = []
    for pmu in plan["pmus"]:
        cpus_csv = ",".join(str(c) for c in pmu["cpus"])
        lines.append(f"PMU\t{pmu['name']}\t{pmu['type']}\t{cpus_csv}")
    for p in plan["passes"]:
        pname = p["name"]
        for pmu_name, evs in p["per_pmu"].items():
            for ev in evs:
                lines.append(
                    f"EVENT\t{pname}\t{pmu_name}\t{ev['label']}\t{ev['type']}\t{ev['config']}\t{ev['config1']}\t{ev['scale']}"
                )
    path.write_text("\n".join(lines) + ("\n" if lines else ""))


def main(argv: list[str] | None = None) -> int:
    """Run CLI PMU discovery and write JSON and TSV plans."""
    ap = argparse.ArgumentParser(description="Discover PMU events for bench-stage-counters-i9")
    ap.add_argument("--sysfs", default="/sys", help="sysfs root (for testing)")
    ap.add_argument(
        "--paranoid-file",
        default="/proc/sys/kernel/perf_event_paranoid",
        help="perf_event_paranoid path (for testing)",
    )
    ap.add_argument("--json-out", required=True, help="output JSON plan path")
    ap.add_argument("--tsv-out", required=True, help="output TSV plan path for stage_perf.rs")
    args = ap.parse_args(argv)

    perf_bin = shutil.which("perf")
    plan = build_plan(Path(args.sysfs), Path(args.paranoid_file), perf_bin)
    Path(args.json_out).write_text(json.dumps(plan, indent=2) + "\n")
    write_tsv_plan(plan, Path(args.tsv_out))

    pmu_desc = ", ".join(
        f"{p['name']}(type={p['type']},cpus={len(p['cpus'])},td={p['topdown_mode']})"
        for p in plan["pmus"]
    )
    pass_desc = ", ".join(p["name"] for p in plan["passes"]) or "none (timing-only fallback)"
    print(f"PMUs: {pmu_desc or 'none'} | hybrid={plan['hybrid_pmus']} | passes: {pass_desc}")
    if plan["unavailable"]:
        print(f"Unavailable items recorded: {len(plan['unavailable'])}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
