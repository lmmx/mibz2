"""Focused i9-10900K PMU acquisition and binary verification for K=4 walk L2-miss price a.

Omits l1d_pend_miss.* and uops_issued.any completely, and matches both `default_core/.../`
(perf 6.8.12 on Comet Lake i9-10900K) and `cpu/.../` in `perf list --details`.
"""

import json
import mmap
import os
from pathlib import Path
import re
import resource
import struct
import subprocess
import time

HERE = Path(__file__).resolve().parent
QUAL = HERE.parent / "t116-i9-counter-qualification"

# 06-A5 (SKL/CML): config = event | (umask << 8) | (cmask << 24).
# Explicitly omits l1d_pend_miss.pending, pending_cycles, fb_full and uops_issued.any.
CORE_EVENTS = ("cycles", "instructions", "stalls_l2", "l2_miss")
DIAG_RECORD_EVENTS = ("stalls_l3", "l3_miss")
RECORD_EVENTS = (*CORE_EVENTS, *DIAG_RECORD_EVENTS)

EVENTS = {
    "cycles": (0, 0, "cycles"),
    "instructions": (0, 1, "instructions"),
    "stalls_l2": (4, 0x50005A3, "cycle_activity.stalls_l2_miss"),
    "l2_miss": (4, 0x10D1, "mem_load_retired.l2_miss"),
    "stalls_l3": (4, 0x60006A3, "cycle_activity.stalls_l3_miss"),
    "l3_hit": (4, 0x04D1, "mem_load_retired.l3_hit"),
    "l3_miss": (4, 0x20D1, "mem_load_retired.l3_miss"),
}

# Primary group has only 2 programmable events + 2 fixed; l3_diag has 3 programmable + 2 fixed.
# Both fit comfortably in the 4 programmable counters of an i9-10900K HT logical core.
STAT_GROUPS = {
    "primary": ("cycles", "instructions", "stalls_l2", "l2_miss"),
    "l3_diag": ("cycles", "instructions", "stalls_l3", "l3_hit", "l3_miss"),
}

# Target ~40,000 process samples across an 8-pass (~2.0 s) run => ~20 kHz,
# keeping DWARF-2048 PMI overhead ~1% and perf.data ~88 MB with zero LOST/THROTTLE.
TARGET_PROCESS_SAMPLES = 40_000
DIAG_MIN_PERIOD = 100
RING_BUFFER_SIZE = "64M"
RECORD_SIZE_LIMIT_BYTES = 3 * 1024**3
COMMAND_CAP_SECONDS = 180


def event_arg(key):
    kind, cfg, _ = EVENTS[key]
    return key if kind == 0 else f"r{cfg:x}"


def normalize_event_base(name):
    """Strip PMU prefix (`cpu/`, `default_core/`) and trailing `:modifiers`."""
    text = name.strip()
    m = re.match(r"^(?:default_core|cpu)/([^/]+)/.*$", text, re.I)
    if m:
        text = m.group(1)
    return text.split(":", 1)[0].strip().lower()


def check_event_list(perf_list):
    """Verify every programmable event's exact (event, umask, cmask) in `perf list --details`."""
    for key, (event_type, cfg, name) in EVENTS.items():
        if event_type == 0:
            continue
        hit = re.search(r"(?mi)^  " + re.escape(name) + r"(?:\s*(?:\[|$))", perf_list)
        if not hit:
            raise ValueError(f"perf did not list {name}")
        # Bound the search to this event's indented block before the next top-level event line.
        rest = perf_list[hit.end() : hit.end() + 2000]
        next_entry = re.search(r"(?m)^  \S", rest)
        block = rest[: next_entry.start()] if next_entry else rest
        terms = re.search(r"(?:default_core|cpu)/([^/\n]+)/", block, re.I)
        if not terms:
            raise ValueError(f"no encoding for {name}")
        vals = dict(re.findall(r"(event|umask|cmask)=(0x[0-9a-f]+|\d+)", terms.group(1), re.I))
        if "event" not in vals:
            raise ValueError(f"missing event term for {name}: {terms.group(0)}")
        actual = sum(
            int(vals.get(field, "0"), 0) << shift
            for field, shift in [("event", 0), ("umask", 8), ("cmask", 24)]
        )
        if actual != cfg:
            raise ValueError(f"{key}: on-box {actual:#x}, registered {cfg:#x}")


def inspect_record(path, key, period):
    """Check actual PERFILE2 encoding, constant period, pin, user filter, and zero loss/throttle."""
    with Path(path).open("rb") as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        if data[:8] != b"PERFILE2":
            raise ValueError("unsupported perf.data format")
        entry_size, attrs, attr_bytes, offset, size = struct.unpack_from("<5Q", data, 16)
        if entry_size < 80 or attr_bytes % entry_size or attrs + attr_bytes > len(data):
            raise ValueError("invalid perf attribute section")
        match = []
        for pos in range(attrs, attrs + attr_bytes, entry_size):
            kind, _, config, sample_period, sample_type, _, flags = struct.unpack_from(
                "<II5Q", data, pos
            )
            if (kind, config) == EVENTS[key][:2]:
                match.append((sample_period, sample_type, flags))
        if len(match) != 1:
            raise ValueError(f"wrong encoding for {key}: {match}")
        actual, sample_type, flags = match[0]
        # flags bits: 2=pinned (4), 4=exclude_user (16), 5=exclude_kernel (32), 10=freq (1<<10).
        if actual != period or flags & (1 << 10) or not flags & 4 or not flags & 32 or flags & 16:
            raise ValueError(f"wrong period, pin or user filter for {key}: {match}")
        counts = {}
        end = offset + size
        if end > len(data):
            raise ValueError("truncated perf data section")
        while offset < end:
            record_type, _, length = struct.unpack_from("<IHH", data, offset)
            if length < 8 or offset + length > end:
                raise ValueError("invalid perf record length")
            counts[record_type] = counts.get(record_type, 0) + 1
            offset += length
    # 9=SAMPLE; reject 2=LOST, 5=THROTTLE, 6=UNTHROTTLE, 13=LOST_SAMPLES.
    if not counts.get(9) or any(counts.get(code) for code in (2, 5, 6, 13)):
        raise ValueError(f"absent samples, loss or throttling: {counts}")
    return {
        "encoding": list(EVENTS[key][:2]),
        "sample_type": sample_type,
        "flags": flags,
        "record_counts": {str(k): v for k, v in sorted(counts.items())},
        "sample_records": counts[9],
    }


def parse_stats(path, keys):
    """Parse `perf stat --no-scale --no-big-num -x ;` requiring 100% concurrent scheduling."""
    vals = {}
    expected_args = {event_arg(k).lower(): k for k in keys}
    for line in Path(path).read_text().splitlines():
        if not line or line.startswith("#"):
            continue
        cols = line.split(";")
        if len(cols) < 5 or not cols[0].strip().isdigit():
            raise ValueError(f"unsupported or unscheduled group: {line}")
        base = normalize_event_base(cols[2])
        key = expected_args.get(base)
        if key is None or key in vals:
            raise ValueError(f"unexpected group event: {line}")
        if int(cols[3]) <= 0 or float(cols[4]) != 100.0:
            raise ValueError(f"group did not run together at 100%: {line}")
        vals[key] = int(cols[0])
    if set(vals) != set(keys):
        raise ValueError(f"incomplete group: {vals}")
    return vals


def remaining(deadline):
    seconds = deadline - time.monotonic()
    if seconds <= 0:
        raise TimeoutError("PMU time budget spent")
    return min(seconds, COMMAND_CAP_SECONDS)


def stat(cmd, group_name, path, deadline):
    """Run one strong pinned user-mode perf stat group."""
    keys = STAT_GROUPS[group_name]
    spec = "{" + ",".join(event_arg(k) for k in keys) + "}:uD"
    result = subprocess.run(
        [
            "perf",
            "stat",
            "--no-scale",
            "--no-big-num",
            "-x",
            ";",
            "-o",
            str(path),
            "-e",
            spec,
            "--",
            *map(str, cmd),
        ],
        check=True,
        capture_output=True,
        text=True,
        timeout=remaining(deadline),
    )
    return parse_stats(path, keys), result.stderr


def limit_record_size():
    resource.setrlimit(resource.RLIMIT_FSIZE, (RECORD_SIZE_LIMIT_BYTES, RECORD_SIZE_LIMIT_BYTES))


def record(cmd, key, period, cpu, temp, out, label, deadline, retain=False):
    """Record one single-event constant-period DWARF call-chain capture and attribute it."""
    path = Path(temp) / "sample.data"
    path.unlink(missing_ok=True)
    base = event_arg(key)
    event = base + ":uD"
    log_path = Path(out) / (label + ".log")
    with log_path.open("w") as log:
        subprocess.run(
            [
                "perf",
                "record",
                "--no-buildid-cache",
                "-m",
                RING_BUFFER_SIZE,
                "-o",
                str(path),
                "--sample-cpu",
                "-P",
                "--call-graph",
                "dwarf,2048",
                "-e",
                event,
                "-c",
                str(period),
                "--",
                *map(str, cmd),
            ],
            check=True,
            stdout=log,
            stderr=log,
            preexec_fn=limit_record_size,
            timeout=remaining(deadline),
        )
    meta = inspect_record(path, key, period)
    elf = subprocess.check_output(["readelf", "-n", str(cmd[0])], text=True)
    build_id = re.search(r"Build ID: ([0-9a-f]+)", elf)
    ids = subprocess.check_output(["perf", "buildid-list", "-i", str(path), "--with-hits"], text=True)
    if not build_id or not any(
        line.split(maxsplit=1) == [build_id.group(1), str(cmd[0])] for line in ids.splitlines()
    ):
        raise ValueError(f"{label}: driver build-id mismatch")
    meta["build_id"] = build_id.group(1)
    if retain:
        from build import sha

        retained = Path(out).parent / (Path(out).name + "-instructions4.data")
        os.link(path, retained)
        meta["retained_recording"] = {"path": retained.name, "sha256": sha(retained)}

    env = dict(os.environ, T116_CPU=str(cpu), T116_EVENT_BASE=base.lower())
    result = subprocess.run(
        ["perf", "script", "--demangle", "-i", str(path), "-s", str(HERE / "reader.py")],
        env=env,
        check=True,
        capture_output=True,
        text=True,
        timeout=remaining(deadline),
    )
    obj = json.loads(result.stdout)
    if (
        obj["period"] != period
        or obj["samples"]["all"] != meta["sample_records"]
        or normalize_event_base(obj["event"]) != base.lower()
    ):
        raise ValueError(f"{label}: incomplete sample/readback: {obj}")
    obj.update(meta)
    return obj
