"""Default-feature v0.5.42 stage account. No access to the retrospective price or floor tables."""
from __future__ import annotations

import csv
import hashlib
import io
import json
import math
import statistics
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
VERSION = "0.5.42"
TAG = "v" + VERSION
COMMIT = "139e39d32f452fc86df4fcc0b93f2b9b2301da32"
BUILD = ("src", "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", ".cargo", "build.rs")
TREE = "bc3596780078c62c2b9edfeca8c8afce436524bdf68c988de54ad3b1dca7172b"
PINS = {
    "demand/census.json": "3707e11abc6ac835d278244200f0ce6eb60d35dd73e1e70eea99dc41efb11e54",
    "operation_counts.py": "a1ffaa22fd5c17e85b1376bd6f4252409a4c674bc10359f4c168837fdf0466b2",
    "recalibration/model.py": "4eb2da1ecfdfc9846415af08da71a36cce230a56ca32cb31f8f7899b67e21663",
    "demand/frozen.json": "f026c793a3f1761f112e7cd1c0e822200d0c21965b1711f8b6a274a9eb270c67",
    "calibrations/v0.5.42/calibration.json": "3810bb5d13426ad86f5068cd0feec54981b9b64fe942f25c8c69aafdc6ba9301",
    "calibrations/v0.5.42/ledger.json": "af4d065a46bd8fe0cf278483c29afebd8f0436b34f9330966f4be08d4efb43f6",
    "calibrations/v0.5.42/validation.json": "b259c5005ec37e228bd8b46195775d4c8fb7b0fc3e9b52c49a1e7ddd883f5c40",
    "recalibration/plan.json": "00283d91f0b5fda821a6637495154c20b7f4431a0fabf1f606164deae7d6e878",
    "recalibration/stages.py": "6d1950c74c4e4af10ab67df47c5752c7ee62bc9f9614304ab4830d5132f7703a",
    "recalibration/driver.rs": "5ad422f15455244ba60b44e00f3f78cab39a2bad7a95db7212a043678bbc893b",
    "recalibration/counts.rs": "f7abe358deb4d762477fb230ce057b038e0213a03c6574604fbe36fd15a90a34",
}
ROUTES = ("one", "whole", "stream", "memory")
ALIASES = {"1t": "one", "10t_direct": "whole", "10t_stream": "stream"}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def check_source(ref="HEAD", root=ROOT):
    """Match git objects, even in a shallow clone. Local changes also void HEAD."""
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=root, stderr=subprocess.PIPE)

    tree = git("ls-tree", "-r", ref, "--", *BUILD)
    if digest(tree) != TREE:
        raise ValueError(f"{ref}: decoder or build differs from {TAG}")
    if ref == "HEAD" and git("status", "--porcelain", "--untracked-files=all", "--", *BUILD):
        raise ValueError("dirty source/build inputs")


def input_work(text, size):
    """Guard the Open density proxy. It cannot see the header gate, actual routing or retries."""
    from recalibration.model import sum_counts
    table = csv.DictReader(io.StringIO(text), delimiter="\t")
    if table.fieldnames != "block bits syms records n m strips quads out".split():
        raise ValueError("expected counts.rs TSV")
    affected = []
    for i, data in enumerate(table):
        if None in data or None in data.values():
            raise ValueError("malformed work row")
        r = {k: int(v) for k, v in data.items()}
        n, m, records, strips = (r[k] for k in ("n", "m", "records", "strips"))
        if (r["block"] != i or min(r.values()) < 0 or not 0 < records <= n <= 900000
                or m + strips*17 > n or not r["out"] or not r["bits"]):
            raise ValueError(f"invalid work row {i}")
        # src/open.rs OpenCellsOf::cap and Cap::dense, src/bwt.rs MIN_SEGMENTED.
        dense = records * 10 >= n and (m > min(256000, n*27//100) or strips > 16384)
        if n >= 65536 and (records*64 < n or records*100 >= 21*n or dense):
            affected.append((i, n))
    counts = sum_counts(text, size)
    if not counts["blocks"] or counts["bits"] > 8 * size:
        raise ValueError("missing blocks or compressed size too small")
    return counts, dict(large_exclusions=[i for i, _ in affected], rows=sum(n for _, n in affected))


class Account:
    def __init__(self, ref="HEAD", root=ROOT):
        check_source(ref, root)
        base = root / "research/cost-map"
        docs = {}
        for name, pin in PINS.items():
            data = (base / name).read_bytes()
            if digest(data) != pin:
                raise ValueError(f"unreviewed calibration input: {name}")
            if name.endswith(".json"):
                docs[Path(name).stem] = json.loads(data)
        self.cal, self.plan, self.frozen = docs["calibration"], docs["plan"], docs["frozen"]
        self.census = docs["census"]
        if self.census["source"] != COMMIT or self.census["hook_sha256"] != PINS["operation_counts.py"]:
            raise ValueError("census identity mismatch")
        self.ledger, self.validation = docs["ledger"], docs["validation"]
        run = self.cal["run"]
        if (self.cal["provisional"] or self.cal["reference"]["verdict"] != "AGREES"
                or run["target_commit"] != COMMIT or "i9-10900K" not in run["machine"]["cpu"]
                or any(d["commit"] != COMMIT for d in (self.cal, self.ledger, self.validation))):
            raise ValueError("unverified measurement identity")
        self.identity = dict(release=TAG, commit=COMMIT, build="release/default", tree_sha256=TREE,
                             rustc=run["rustc"][TAG], binary_sha256=run["binaries"][TAG],
                             machine=run["machine"]["cpu"], evidence=self.cal["evidence"])

    def coverage(self, route, key, gate=None):
        actual = self.census["files"].get(key, {}).get(route)
        rows = actual["segmented"]["large_rows"] if actual else (gate or {}).get("rows")
        return dict(large_fallback_rows=rows, origin="instrumented" if actual else "gate proxy" if gate else "unchecked",
                    missing_price="large fallback" if rows else None,
                    scope="Large fallback has no calibration support. Other path changes may be invisible.")

    def predict(self, route, counts, factors=None):
        """Scale a stage's user work only. Kernel time stays output-priced. Never charge a stage twice."""
        if route not in ROUTES:
            raise ValueError(f"unmeasured API: {route}")
        mode = self.cal["modes"][route]
        factors = factors or {}
        missing = set(factors) - (mode["stages"].keys() - {"libc", "unmapped", "driver"})
        if missing:
            raise ValueError(f"unpriced stages: {sorted(missing)}")
        for k in {"out"} | {s["unit"] for s in mode["stages"].values()}:
            if not math.isfinite(counts[k]) or counts[k] < 0:
                raise ValueError(f"invalid count: {k}")
        stages = {}
        for name, s in mode["stages"].items():
            f = factors.get(name, 1)
            if not math.isfinite(f) or f < 0:
                raise ValueError(f"invalid factor for {name}")
            n = counts[s["unit"]]
            user = s["user_ns_per_unit"] * f * n / 1e6
            kernel = s["kernel_ns_per_byte"] * counts["out"] / 1e6
            stages[name] = dict(unit=s["unit"], count=n, user_ms=user, kernel_ms=kernel, cpu_ms=user + kernel)
        cpu = sum(p["cpu_ms"] for p in stages.values())
        wall = cpu / mode["parallelism"]
        if not math.isfinite(wall) or wall <= 0:
            raise ValueError("invalid predicted time")
        return dict(route=route, calibration_file=mode["file"], processors=mode["parallelism"],
                    stages=stages, cpu_ms=cpu, wall_ms=wall, gb_s=counts["out"] / wall / 1e6)

    def forecast(self, route, counts):
        """Predeclared challenger for new December chunks only. c02/c05 are development data here."""
        mode = self.cal["modes"][route]
        original = self.predict(route, counts)["wall_ms"]
        ratios = [c["measured_ms"] / c["wall_ms"] for c in self.validation["cells"] if c["mode"] == route]
        scale = statistics.median(ratios)
        return dict(mode=route, account_ms=original, transfer_ms=original * scale,
                    development_range_ms=[original * r for r in (min(ratios), max(ratios))],
                    by_bytes_ms=mode["wall_ms"] * counts["out"] / self.plan["files"][mode["file"]]["out"])

    def replay(self):
        cells = []
        for c in self.validation["cells"]:
            counts = self.plan["files"][c["file"]]["counts"]
            wall = self.predict(c["mode"], counts)["wall_ms"]
            if not math.isclose(wall, c["wall_ms"], rel_tol=1e-12):
                raise ValueError("historical prediction drift")
            cells.append(c | residual(wall, c["measured_ms"], c["measured_interval"])
                         | {"coverage": self.coverage(c["mode"], c["file"])})
        return dict(cells=cells, **summary(cells))


def residual(predicted, measured, interval):
    return dict(residual_ms=predicted - measured, error_pct=100 * (predicted / measured - 1),
                residual_interval_ms=[predicted - bound for bound in reversed(interval)])


def summary(cells):
    errors = [c["error_pct"] for c in cells]
    return dict(bias_pct=statistics.mean(errors), mae_pct=statistics.mean(map(abs, errors)),
                worst_pct=max(map(abs, errors)), fast=sum(e < 0 for e in errors), n=len(errors))


# A many-to-many crosswalk, never a list of charges to add. The ledger's source
# sets include possible includes. They are invalidation scopes, not hit counts.
MIGRATION = {
    "huffman_scan": ("split", "huffman_scan joined_front", "Scan in huff/block or joined lanes, including the fused Huffman/rank loop once."),
    "mtf_rle2": ("split", "mtf_rle2 rank_front joined_front", "Residual MTF/zero runs, rank construction and fused scan. Records proxy the rank loop."),
    "rle1, fallback_bwt, crc on unfused routes": ("split", "rle1 fallback_bwt crc spelling", "RLE edits, Segmented or Cells fallback, CRC and inline emission. Output is a weak proxy for fallback."),
    "pass1, elim_construct, elimination, elim_seal": ("aggregate", "pass1 rank_front joined_front induction", "First pass partly fused into front. Endpoint construction, elimination and sealing share induction. No VM split."),
    "chase_or_walk, spelling, spell_settle": ("split", "chase_or_walk spelling rle1 crc", "Tour traversal, program copies and settlement by sampled PC. Retire the combined addend."),
    "magic_scan": ("replace", "magic_scan", "AVX2 candidate search on whole and memory only."),
    "other_overhead": ("split", "other_overhead libc driver unmapped", "Scheduling and allocation. Preserve caller-unresolved libc, reader consumption and unknown samples separately."),
    "par_fused stage table": ("retire", "", "Internal pooled route has no independent cell. Neither whole nor memory is an alias for this table."),
    "wiring": ("replace", "wiring", "OutQ links and retained edge construction. Use the measured aggregate, drop the 0.65 multiplier."),
    "wiring band_ns": ("retire", "wiring", "Count actual bands per route. No marginal price. Included in wiring."),
    "long_visit ns (1 thread)": ("unpriced", "chase_or_walk spelling", "LONG visits within the tour, sealed tag count only, no current ns/visit. One only."),
    "long_visit ns (10 threads)": ("unpriced", "chase_or_walk spelling", "Contended LONG visits. Whole has edited tags. Never convert the solo cycles at another clock."),
    "first_touch per page": ("unpriced", "", "Fresh page faults are included in stage kernel time. Output bytes proxy kernel work, not a count of faults."),
    "first_touch matched (single worker, ten workers, co-running increment, residual)": ("retire", "", "Old 4 KiB control and unnamed residual. Need matched fresh/reused outputs to price the increment."),
    "stream workers (6)": ("retire", "", "Use observed role counts and busy shares on stream. Thread count is not achieved parallelism."),
    "output release inside the timer": ("retire", "", "Release and hashing are outside the measured whole-output calls. No free-time subtraction."),
    "tail factors (decode_parallel, par_fused)": ("retire", "", "Use measured CPU/wall per API. Independent imbalance, startup and tail still unpriced."),
}


def audit(account, registry):
    if len(registry) != len(MIGRATION) or {e["price"] for e in registry} != MIGRATION.keys():
        raise ValueError("registration and migration differ")
    result = {}
    for e in registry:
        key = e["price"]
        action, names, why = MIGRATION[key]
        cells = {}
        for route, mode in account.cal["modes"].items():
            if key.startswith("long_visit") and (route == "one") != ("1 thread" in key):
                continue
            if key.startswith("stream workers") and route != "stream":
                continue
            if key.startswith(("output release", "first_touch")) and route not in ("one", "whole"):
                continue
            if key.startswith("tail factors") and route != "whole":
                continue
            counts = account.plan["files"][mode["file"]]["counts"]
            stages = {}
            for name in names.split():
                if name in mode["stages"]:
                    unit = mode["stages"][name]["unit"]
                    stages[name] = dict(unit=unit, count=counts[unit],
                                        files=account.ledger["modes"][route]["files"].get(name, []))
            if stages or not names:
                cells[route] = dict(file=mode["file"], stages=stages, output=counts["out"],
                                    roles=mode["roles"] if not names else None,
                                    processors=mode["parallelism"])
        result[key] = dict(disposition=action, operation=why, cells=cells, release=TAG,
                           legacy_price_used=False)
    return result


def screen(account):
    """Scenario only. Preserve unobserved costs and separate fixed-clock slot demand from user levers."""
    result = {}
    for route, mode in account.cal["modes"].items():
        rows = {}
        for name, stage in mode["stages"].items():
            ctr = mode["counters"].get(name, {})
            share = ctr.get("retiring_pct")
            # Top-down samples include the kernel. Do not add a second fault term.
            priced = share is not None and 0 < share <= 100 and name not in {"driver", "libc", "unmapped", "other_overhead"}
            cpu = stage["cpu_ms"]
            user = cpu - stage["kernel_ms"]
            rows[name] = dict(cpu_ms=cpu, cpu_ms_interval=stage["cpu_ms_interval"], user_ms=user,
                              kernel_ms=stage["kernel_ms"], instructions=ctr.get("instructions"),
                              fixed_mix_10pct_user_ms=0.1 * user / mode["parallelism"],
                              slot_floor_cpu_ms=cpu * share / 100 if priced else None)
        # Full use of the four retirement slots for each priced stage, historical mix held fixed.
        service = {k: v["slot_floor_cpu_ms"] if v["slot_floor_cpu_ms"] is not None else v["cpu_ms"]
                   for k, v in rows.items()}
        floor = sum(service.values()) / mode["parallelism"]
        if route == "stream":
            floor = max(floor, service["huffman_scan"])
        result[route] = dict(file=mode["file"], wall_ms=mode["wall_ms"], slot_floor_ms=floor,
                             kernel_ms=sum(x["kernel_ms"] for x in rows.values()),
                             stages=dict(sorted(rows.items(), key=lambda item: -item[1]["user_ms"])))
    return result
