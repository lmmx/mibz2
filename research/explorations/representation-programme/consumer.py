"""Consumer admission screen. Never use a proxy as a new physical measurement."""

import csv
import json
from pathlib import Path

from score import LAW

HERE = Path(__file__).resolve().parent
MAP = HERE.parents[1] / "cost-map/results"
ARMS = "AQMWD"


def read(path):
    """Read the recorded table headers and rows."""
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def hot_lines():
    """Replay the catalogue fixture's four initial rows and masked transitions."""
    # catalogue-kernels/src/main.rs and reference.rs::chase_k4
    x = 0x9E3779B97F4A7C15
    edges = []
    for _ in range(16384):
        x ^= x >> 12
        x ^= (x << 25) & ((1 << 64) - 1)
        x ^= x >> 27
        edges.append(((x * 0x2545F4914F6CDD1D) >> 42) & 16383)
    indices = [0, 4096, 8192, 12288]
    lines = set()
    for _ in range(4096):
        lines.update(i // 16 for i in indices)
        indices = [edges[i] for i in indices]
    return len(lines)


def evaluate():
    """Reprice per-block cache counts and preserve the price-book provenance."""
    prices = json.loads((MAP / "i9-prices.json").read_text())
    cat = json.loads((MAP / "primitive-catalogue.json").read_text())
    prim = prices["atlas_primitives"]
    hot = next(x for x in cat["entries"] if x["arm"] == "chase_k4")
    service = min(hot["ns_per_unit_default"], hot["ns_per_unit_jcc32"])
    counts = prices["counts_x1"]
    blocks = {int(x["block"]): x for x in read(MAP / "block-costs.tsv") if int(x["is_open"])}
    rows = read(HERE / "access.tsv")
    keys = {(int(row["block"]), row["arm"]) for row in rows}
    if len(rows) != 233 * 5 or keys != {(i, a) for i in blocks for a in ARMS}:
        raise ValueError("missing or duplicate block/arm")
    # Keep each measured ten-thread set together. Give placement, dispatch,
    # table construction, copying, joins and all other work away.
    surround = {}
    for build, modes in prices["stage_counters_i9"].items():
        roles = modes["10t_direct"]["roles"].values()
        surround[build] = {
            stage: sum(x["stages_ms_med"][stage] for x in roles)
            for stage in ("huffman_scan", "mtf_rle2", "rle1", "crc")
        }
    out = 4 * counts["out_bytes_all"]
    steps = 4 * counts["n"]
    fixed = min(sum(s.values()) for s in surround.values()) / 10
    report = {
        "x4_front_and_settle_cpu_ms": surround,
        "fixed_wall_ms": fixed,
        "steps": steps,
        "bytes": out,
        "budget_ns_per_step": (83.88 - fixed) * 1e7 / steps,
        "service_proxy_ns": service,
        "service_fixture_lines": hot_lines(),
        "scope": "32 segmented walks, simulated cache mix, hot chase_k4 service transfer",
        "gate": "empirical admission only, no measured 32-lane throughput or constructor time",
        "arms": {},
    }
    for arm in ARMS:
        sizes = []
        latency = traffic = charged = probes = skips = 0
        l2_misses = concurrent = 0
        for row in rows:
            if row["arm"] != arm:
                continue
            b = blocks[int(row["block"])]
            n, r, p, l1, l2, llc, ff = (
                int(row[k]) for k in ("n", "r", "probes", "l1_miss", "l2_miss", "llc_miss", "skips")
            )
            if (int(b["n"]), int(b["mtf_runs"]), 32) != (n, r, int(row["lanes"])):
                raise ValueError("trace identity")
            if not (p >= l1 >= l2 >= llc >= 0):
                raise ValueError("cache counts")
            size = {"A": 8 * r, "Q": 8 * r, "M": 12 * r, "W": 40 * r + 1088, "D": 4 * n}[arm]
            sizes.append(size)
            # Ignore the first touch of every line, including lines which
            # could not all have remained in cache after construction.
            cold = {
                "A": (r + 7) // 8,
                "Q": (r + 7) // 8,
                "M": (r + 7) // 8 + (r + 15) // 16,
                "W": 9 * ((r + 15) // 16),
                "D": (n + 15) // 16,
            }[arm]
            misses = max(0, llc - cold)
            charged += max(0, l1 - cold)
            probes += p
            l2_misses += l2
            pairs = [int(row[k]) for k in ("pair_l1", "pair_l2", "pair_llc")]
            if not (n >= pairs[0] >= pairs[1] >= pairs[2] >= 0) or (arm != "M" and any(pairs)):
                raise ValueError("concurrent piece and hint")
            concurrent += pairs[0]
            # Only the slower load of the two enters the latency chain.
            critical_l1, critical_l2, critical_llc = [
                miss - both for miss, both in zip((l1, l2, llc), pairs)
            ]
            skips += ff
            # Optimistic tier references. The 1 MiB point is the smallest
            # L3 calibration, not an interpolation at sub-MiB footprints.
            tier = "4m" if size >= 4 * 2**20 else "2m" if size >= 2 * 2**20 else "1m"
            latency += (
                (critical_l1 - critical_l2) * prim["rand_hop_l2_128k"]["ns_10t"]
                + (critical_l2 - critical_llc) * prim["rand_hop_l3_" + tier]["ns_10t"]
                + max(0, critical_llc - cold) * prim["rand_hop_dram_64m"]["ns_10t"]
            )
            traffic += misses * 64
        ns = 4 / out
        service_ns = charged * service * ns
        latency_ns = latency * ns / 32
        bandwidth_ns = traffic * prim["seq_read_dram_byte"]["ns_10t"] * ns
        # More favorable still, treat two independent misses in M as a
        # single serviced access, including in the cold discount.
        merge_pair_ns = max(0, charged - concurrent) * service * ns
        floor = max(service_ns, latency_ns, bandwidth_ns)
        wall = floor * out / 1e7
        report["arms"][arm] = {
            "law": LAW[arm],
            "table_KiB_min_mean_max": [
                v / 1024 for v in (min(sizes), sum(sizes) / len(sizes), max(sizes))
            ],
            "probes_per_step": probes * 4 / steps,
            "skips_per_step": skips * 4 / steps,
            "charged_per_step": charged * 4 / steps,
            "l2_misses_per_step": l2_misses * 4 / steps,
            "service_ns_per_byte": service_ns,
            "ideal32_latency_ns_per_byte": latency_ns,
            "stream_ns_per_byte": bandwidth_ns,
            "latency_only_lanes_required": latency_ns * 32 * out / ((83.88 - fixed) * 1e7),
            "one_service_per_pair_wall_ms": fixed
            + max(merge_pair_ns, latency_ns, bandwidth_ns) * out / 1e7,
            "no_service_transfer_wall_ms": fixed + max(latency_ns, bandwidth_ns) * out / 1e7,
            "reuse_dram_bytes_x4": int(traffic * 4),
            "consumer_ns_per_byte": floor,
            "consumer_wall_ms": wall,
            "decode_wall_ms": wall + fixed,
            "free_mtf_decode_ms": wall
            + min(sum(v for k, v in s.items() if k != "mtf_rle2") for s in surround.values()) / 10,
            "break_even_ns_per_charged_access": (83.88 - fixed) * 1e7 / (charged * 4),
            "decision": "STOP" if wall + fixed >= 83.88 else "REVIEW",
        }
    return report


if __name__ == "__main__":
    print(json.dumps(evaluate(), indent=2))
