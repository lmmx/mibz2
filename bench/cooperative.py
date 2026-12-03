"""Execute one prospectively registered balanced batch, under the workstation lock.

Exit 75 means a complete, archived batch is resumable. Any other failure retains
an inflight marker and cannot silently spend the measurement budget again.
This protocol demonstration is not a production acceptance or release scorer.
"""

import argparse
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import time


def digest(data):
    return hashlib.sha256(data).hexdigest()


def save(path, value):
    with path.open("x") as out:
        json.dump(value, out, sort_keys=True)
        out.flush()
        os.fsync(out.fileno())
    fd = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def registration_digest(plan):
    return digest(json.dumps(plan, sort_keys=True).encode())


def validate(plan):
    if plan["purpose"] not in ("protocol-demo", "diagnostic") or plan["order"] != [
        "a",
        "b",
        "b",
        "a",
    ]:
        raise ValueError("only prospectively balanced diagnostics are supported")
    for key in ("batches", "rounds_per_batch", "warmups"):
        if type(plan[key]) is not int or not 1 <= plan[key] <= 100:
            raise ValueError(f"invalid finite {key}")
    if not 0 <= plan["settle_seconds"] <= 60 or not 0 < plan["budget_seconds"] <= 3600:
        raise ValueError("invalid cumulative budget/settling")
    for arm in ("a", "b"):
        if not plan["commands"][arm] or not all(isinstance(s, str) for s in plan["commands"][arm]):
            raise ValueError("invalid command")
    for name, expected in plan["files"].items():
        if digest(Path(name).read_bytes()) != expected:
            raise ValueError(f"changed input/build: {name}")


def records(state, plan, identity):
    result = []
    paths = sorted(state.glob("batch-*.json"))
    for i, path in enumerate(paths):
        if path.name != f"batch-{i:04d}.json":
            raise ValueError("missing/duplicate batch")
        raw = path.read_bytes()
        if (state / f"batch-{i:04d}.sha256").read_text() != digest(raw):
            raise ValueError("corrupt batch")
        row = json.loads(raw)
        expected = plan["order"] * plan["rounds_per_batch"]
        if (
            row["identity"] != identity
            or row["index"] != i
            or [r["arm"] for r in row["samples"]] != expected
        ):
            raise ValueError("mixed identity or incomplete balanced unit")
        if any(
            r["stdout_sha256"] != plan["stdout_sha256"]
            or not math.isfinite(r["seconds"])
            or r["seconds"] <= 0
            for r in row["samples"]
        ):
            raise ValueError("invalid measurement/output")
        if not math.isfinite(row["effort_seconds"]) or row["effort_seconds"] <= 0:
            raise ValueError("invalid effort accounting")
        result.append(row)
    if len(list(state.glob("batch-*.sha256"))) != len(result):
        raise ValueError("missing batch/checksum")
    if len(result) > plan["batches"]:
        raise ValueError("excess budget")
    return result


def verify(state, plan, identity):
    if identity["registration"] != registration_digest(plan):
        raise ValueError("registration digest mismatch")
    rows = records(state, plan, identity)
    if len(rows) != plan["batches"] or (state / "inflight").exists():
        raise ValueError("incomplete grid")
    if sum(r["effort_seconds"] for r in rows) > plan["budget_seconds"]:
        raise ValueError("cumulative budget exceeded")
    return rows


def step(plan_path, state, pin, publish=True):
    plan = json.loads(plan_path.read_text())
    validate(plan)
    head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if head != pin:
        raise ValueError("source pin changed")
    identity = {
        "pin": pin,
        "registration": registration_digest(plan),
        "host": platform.node(),
        "machine": platform.machine(),
        "kernel": platform.release(),
        "affinity": sorted(os.sched_getaffinity(0)),
        "python": sys.version,
        "executables": {
            arm: digest(Path(shutil.which(command[0]) or command[0]).read_bytes())
            for arm, command in plan["commands"].items()
        },
    }
    state.mkdir(parents=True, exist_ok=True)
    registration = state / "identity.json"
    fresh = not registration.exists()
    if registration.exists():
        if (
            json.loads(registration.read_text()) != identity
            or json.loads((state / "plan.json").read_text()) != plan
        ):
            raise ValueError("changed registration or host regime")
    else:
        save(registration, identity)
        save(state / "plan.json", plan)
    rows = records(state, plan, identity)
    if (state / "inflight").exists() or (state / "complete").exists():
        raise ValueError("attempt already complete or interrupted; no retry")
    if len(rows) >= plan["batches"]:
        raise ValueError("publication/finalization recovery required; no measurement retry")
    if not fresh:
        resume = json.loads((state.parent / "resumable").read_text())
        if resume != {"pin": pin, "next": len(rows)}:
            raise ValueError("missing or reset progress")
    (state.parent / "resumable").unlink(missing_ok=True)
    index = len(rows)
    save(state / "inflight", {"index": index, "identity": identity})
    started = time.monotonic()
    spent = sum(r["effort_seconds"] for r in rows)

    def run(arm):
        remaining = plan["budget_seconds"] - spent - (time.monotonic() - started)
        if remaining <= 0:
            raise ValueError("cumulative budget exhausted")
        before = time.monotonic()
        result = subprocess.run(
            plan["commands"][arm], capture_output=True, check=True, timeout=remaining
        )
        elapsed = time.monotonic() - before
        if digest(result.stdout) != plan["stdout_sha256"]:
            raise ValueError("incorrect output")
        return {"arm": arm, "seconds": elapsed, "stdout_sha256": digest(result.stdout)}

    # The demo studies complete process decodes (startup included), with identical
    # warmup and settling on every resume. It asserts no physical speed effect.
    time.sleep(plan["settle_seconds"])
    for _ in range(plan["warmups"]):
        for arm in plan["order"]:
            run(arm)
    samples = [run(arm) for arm in plan["order"] * plan["rounds_per_batch"]]
    effort = time.monotonic() - started
    if spent + effort > plan["budget_seconds"]:
        raise ValueError("cumulative budget exhausted")
    path = state / f"batch-{index:04d}.json"
    save(path, {"identity": identity, "index": index, "samples": samples, "effort_seconds": effort})
    with (state / f"batch-{index:04d}.sha256").open("x") as out:
        out.write(digest(path.read_bytes()))
        out.flush()
        os.fsync(out.fileno())
    # Archive before permitting another batch. A lost publication is recovery,
    # never a fresh run. Partial bundles carry no final evidence receipt.
    if publish:
        import tempfile

        root = Path("target/cooperative")
        root.mkdir(parents=True, exist_ok=True)
        bundle = Path(tempfile.mkdtemp(prefix=f"{pin[:12]}-{index:04d}-", dir=root))
        for item in state.iterdir():
            if item.is_file() and item.name != "inflight":
                shutil.copy(item, bundle / item.name)
        (bundle / "commits.txt").write_text(f"head {pin}\n")
        final = index + 1 == plan["batches"]
        outcome = "COMPLETE protocol demonstration" if final else "PARTIAL balanced batch"
        (bundle / "outcome.txt").write_text(f"{outcome}; no acceptance verdict\n")
        if final:
            verify(bundle, plan, identity)
        subprocess.run(["bash", "bench/bundle.sh", str(bundle)], check=True)
        env = dict(os.environ)
        if not final:
            env.pop("WORKSTATION_ATTEMPT", None)
        subprocess.run(["bash", "bench/submit.sh", f"{bundle}.tar.gz"], env=env, check=True)
    (state / "inflight").unlink()
    if index + 1 == plan["batches"]:
        verify(state, plan, identity)
        save(
            state / "complete",
            {"outcome": "protocol demonstration complete; no performance verdict"},
        )
        return 0
    save(state.parent / "resumable", {"pin": pin, "next": index + 1})
    return 75


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plan", type=Path)
    parser.add_argument("state", type=Path)
    parser.add_argument("pin")
    parser.add_argument(
        "--verify", action="store_true", help="read-only complete-grid verification"
    )
    args = parser.parse_args()
    if args.verify:
        identity = json.loads((args.state / "identity.json").read_text())
        if identity["pin"] != args.pin:
            raise ValueError("wrong evidence pin")
        verify(args.state, json.loads(args.plan.read_text()), identity)
        print("complete registered grid; no performance verdict")
        return 0
    # Inherits the same open file description; never adds another execution lock.
    fcntl.flock(int(os.environ["WORKSTATION_LOCK_FD"]), fcntl.LOCK_EX | fcntl.LOCK_NB)
    try:
        return step(args.plan, args.state, args.pin)
    except (ValueError, OSError, KeyError, subprocess.SubprocessError) as exc:
        print(f"cooperative: refused/failed: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
