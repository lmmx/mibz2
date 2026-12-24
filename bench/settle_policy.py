"""The release recipes' settle before each timed run, by placement family.

`ab run --settle S` was the length of an idle sample of the other processes taken before
every run (2 s by default): most of a release's i9 time (about 57 of the 0.5.33 sweep's 63
minutes, 25 of its preflight's 28). Bench 3.10.0's `--settle 0` keeps that check from the
runs themselves and sleeps before none; `--settle-at T=S` pauses only at chosen thread counts.

bench/settle_policy.json holds, for each family (`pinned`: --spread, the held spinner where
the recipe holds one; `unpinned`: every online CPU), the settle and any per-thread pauses.
It changes only on the readback of the frozen settle-zero comparison
(docs/journal/2026-12-17-settle-zero-registration.md).

    python3 bench/settle_policy.py args --driver AB --family pinned [--threads 1,4,8]

prints the ab options, one per line, for a driver that has the windowed gate, and nothing for
one that has not (it keeps its own 2 s default: a release before the gate, such as 0.5.33's
own harness, runs exactly as it always did). `describe` prints one line for a console or an
inputs record. `--threads` limits `--settle-at` to the counts a run uses and, with `--prefer`,
reports whether the whole run is settle-free (`settle_free`), so a recipe can drop the warm-up
spin (`--prespin-ms`) that only an idle gap needed.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

POLICY = Path(__file__).with_name("settle_policy.json")
FAMILIES = ("pinned", "unpinned")
# A string only an ab with bench 3.10.0's windowed gate carries (its --settle-at refusal).
GATE_MARKER = b"--settle-at expects THREADS=SECONDS"


class PolicyError(ValueError):
    pass


def load(path: Path = POLICY) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    validate(data)
    return data


def _seconds(v, where: str) -> float:
    if isinstance(v, bool) or not isinstance(v, (int, float)) or not v >= 0 or v != v:
        raise PolicyError(f"{where}: seconds must be a number >= 0, not {v!r}")
    if 0 < v < 2:
        # a gap inside the clock's ramp-down (0.2 s: the i9 clock-modes verdict)
        raise PolicyError(f"{where}: {v} s is an idle gap shorter than 2 s; use 0 or at least 2")
    return float(v)


def validate(data: dict) -> None:
    fams = data.get("families")
    if not isinstance(fams, dict) or set(fams) != set(FAMILIES):
        raise PolicyError(f"families must be exactly {FAMILIES}")
    for name, fam in fams.items():
        _seconds(fam.get("settle"), f"{name}.settle")
        at = fam.get("settle_at", {})
        if not isinstance(at, dict):
            raise PolicyError(f"{name}.settle_at must be an object")
        for t, v in at.items():
            if not (isinstance(t, str) and t.isdigit() and int(t) > 0):
                raise PolicyError(f"{name}.settle_at: bad thread count {t!r}")
            _seconds(v, f"{name}.settle_at.{t}")


def supports_gate(driver: Path) -> bool:
    try:
        return GATE_MARKER in Path(driver).read_bytes()
    except OSError:
        return False


def _threads(spec: str | None) -> list[int] | None:
    if not spec:
        return None
    return [int(x) for x in spec.split(",") if x.strip()]


def effective(data: dict, family: str, threads: list[int] | None) -> tuple[float, dict[int, float]]:
    fam = data["families"][family]
    base = float(fam["settle"])
    at = {int(t): float(v) for t, v in fam.get("settle_at", {}).items()}
    if threads is not None:
        at = {t: v for t, v in at.items() if t in threads}
    at = {t: v for t, v in at.items() if v != base}
    return base, at


def ab_args(data: dict, family: str, driver: Path | None, threads: list[int] | None) -> list[str]:
    if driver is not None and not supports_gate(driver):
        return []
    base, at = effective(data, family, threads)
    out = ["--settle", f"{base:g}"]
    if at:
        out += ["--settle-at", ",".join(f"{t}={v:g}" for t, v in sorted(at.items()))]
    return out


def settle_free(data: dict, family: str, driver: Path | None, threads: list[int] | None) -> bool:
    if driver is not None and not supports_gate(driver):
        return False
    base, at = effective(data, family, threads)
    return base == 0 and not at


def describe(data: dict, family: str, driver: Path | None, threads: list[int] | None) -> str:
    args = ab_args(data, family, driver, threads)
    if not args:
        return f"settle: {family}: the driving ab has no windowed gate (before bench 3.10.0); its own default (2 s)"
    return f"settle: {family}: {' '.join(args)} (bench/settle_policy.json, verdict {data.get('verdict') or 'none yet'})"


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    sub = ap.add_subparsers(dest="cmd", required=True)
    for name in ("args", "describe", "settle-free"):
        p = sub.add_parser(name)
        p.add_argument("--driver", type=Path, help="the ab that will run (its gate is checked)")
        p.add_argument("--family", required=True, choices=FAMILIES)
        p.add_argument("--threads", help="the thread counts the run uses")
        p.add_argument("--policy", type=Path, default=POLICY)
    sub.add_parser("check").add_argument("--policy", type=Path, default=POLICY)
    a = ap.parse_args(argv)
    try:
        data = load(a.policy)
    except (OSError, ValueError) as e:
        print(f"settle_policy: {e}", file=sys.stderr)
        return 2
    if a.cmd == "check":
        print("settle_policy: ok")
        return 0
    threads = _threads(a.threads)
    if a.cmd == "args":
        for w in ab_args(data, a.family, a.driver, threads):
            print(w)
    elif a.cmd == "describe":
        print(describe(data, a.family, a.driver, threads))
    else:
        print("yes" if settle_free(data, a.family, a.driver, threads) else "no")
    return 0


if __name__ == "__main__":
    sys.exit(main())
