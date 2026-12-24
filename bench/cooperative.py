"""Execute one prospectively registered balanced batch, under the workstation lock.

Exit 75 means a complete, archived batch is resumable. Any other failure retains
an inflight marker and cannot silently spend the measurement budget again.
Contract: bench/cooperative/LIFECYCLE.md (sections 1, 4-6); the shared reading of attempts is
frontier/tools/experiment_lifecycle.py. Schema 1 is the historical protocol demonstration;
schema 2 adds an owning investigation, roles, a per-batch bound and, for real decoder
comparisons, a `measure` plan executed by bench/coop_measure.py (section 7).

Every batch archives one bundle, `target/<recipe>/<attempt stamp>-batch-NNNN`, carrying
completeness.json: partial bundles hold only their own batch record; the final bundle holds the
plan, identity and every batch record. bench/submit.sh decides batch-NNNN.json versus
evidence.json from that file, on every submission path. Lost local progress is reconstructed
from the archived batch bundles (`--recover`), never by measuring again.
This runner produces no production acceptance or release verdict.

Housed mode (WORKSTATION_HOUSING_STAGING, set by bench/await-submit.sh under the Podman
housing, bench/podman/README.md): this driver is the trusted default-branch copy running on the
host; preparation and measurement run inside the housing container (bench/podman/coop_inner.py)
and everything else (batch state, inflight/resumable/complete markers, bundles, submission)
stays here. The housing regime joins the attempt's identity, so a resumed attempt under another
regime is refused rather than pooled.
"""

import argparse
import datetime as dt
import fcntl
import hashlib
import importlib.util
import io
import json
import math
import os
from pathlib import Path
import platform
import shlex
import shutil
import subprocess
import sys
import tarfile
import time

HERE = Path(__file__).resolve().parent
LIFECYCLE = HERE.parent / "frontier" / "tools" / "experiment_lifecycle.py"
OVERRAN = 3  # exit status of an attempt whose batch exceeded its registered batch_seconds
# The queue runner (bench/run-queue.sh) names, in this variable, a command that answers whether any
# other recipe is waiting for the machine: exit 0 with one waiting entry a line, exit 1 with no
# output when none is, anything else when it cannot tell.
WAITING_PROBE = "WORKSTATION_WAITING_PROBE"


def others_waiting(timeout=180):
    """Asked once, after a batch ran past batch_seconds: ("none", []), ("waiting", entries) or
    ("unknown", why). Unknown, including no probe (a run outside the queue runner), counts as
    waiting, so the allowance applies whenever the answer is not a definite none."""
    command = os.environ.get(WAITING_PROBE, "").strip()
    if not command:
        return "unknown", ["no queue probe: not run by run-queue.sh"]
    try:
        done = subprocess.run(
            shlex.split(command),
            capture_output=True,
            text=True,
            timeout=timeout,
            stdin=subprocess.DEVNULL,
        )
    except (OSError, ValueError, subprocess.SubprocessError) as e:
        return "unknown", [f"queue probe failed: {type(e).__name__}"]
    lines = [line.strip()[:200] for line in done.stdout.splitlines() if line.strip()][:20]
    if done.returncode == 1 and not lines:
        return "none", []
    if done.returncode == 0 and lines:
        return "waiting", lines
    return "unknown", [f"queue probe exit {done.returncode}", *lines]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def utc():
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def save(path, value, sort_keys=True):
    with path.open("x") as out:
        json.dump(value, out, sort_keys=sort_keys)
        out.flush()
        os.fsync(out.fileno())
    fd = os.open(path.parent, os.O_RDONLY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def _load(name, path):
    mod = sys.modules.get(name)
    if mod is None:
        spec = importlib.util.spec_from_file_location(name, path)
        if spec is None or not Path(path).exists():
            raise ValueError(f"{path} is unavailable")
        mod = importlib.util.module_from_spec(spec)
        sys.modules[name] = mod
        spec.loader.exec_module(mod)
    return mod


def lifecycle():
    """frontier/tools/experiment_lifecycle.py (schema 2 registration only)."""
    return _load("experiment_lifecycle", LIFECYCLE)


def measure_module():
    """bench/coop_measure.py (coop-scientific-execution); COOP_MEASURE_MODULE for fixtures."""
    path = os.environ.get("COOP_MEASURE_MODULE") or HERE / "coop_measure.py"
    try:
        return _load("coop_measure", path)
    except ValueError as exc:
        raise ValueError(f"measure plans need bench/coop_measure.py: {exc}") from None


def kernel_bench_module():
    """bench/coop_kernel_bench.py (i9-kernel-bench); COOP_KERNEL_BENCH_MODULE for fixtures."""
    path = os.environ.get("COOP_KERNEL_BENCH_MODULE") or HERE / "coop_kernel_bench.py"
    try:
        return _load("coop_kernel_bench", path)
    except ValueError as exc:
        raise ValueError(f"kernel_bench plans need bench/coop_kernel_bench.py: {exc}") from None


def housing():
    """The housing container link in housed mode, else None."""
    staging = os.environ.get("WORKSTATION_HOUSING_STAGING")
    if not staging:
        return None
    return _load("housing", HERE / "podman" / "housing.py").Housed(staging)


# Where git and submission run: the current checkout natively; under the housing the trusted host
# checkout (never the exact-pin clone, whose .git the container can write).
GIT_CWD = None


def relative_plan(plan_path):
    """The plan's path inside the source checkout (the container sees the same tree)."""
    p = Path(plan_path)
    return str(p.resolve().relative_to(Path.cwd().resolve()) if p.is_absolute() else p)


def registration_digest(plan):
    return digest(json.dumps(plan, sort_keys=True).encode())


def completeness(attempt, registration, index, batches):
    """Identical to experiment_lifecycle.completeness_record (kept local: schema 1 runs where
    the frontier tools are not installed)."""
    return {
        "schema": 1,
        "attempt": attempt,
        "registration": registration,
        "batch": index,
        "batches": batches,
        "completeness": "final" if index + 1 == batches else "partial",
    }


def schema(plan):
    return plan.get("schema", 1)


def roles(plan, pin):
    """Registered roles; schema 1 knows only its dispatched pin as candidate."""
    return dict(plan["roles"]) if schema(plan) == 2 else {"candidate": pin}


def _validate_commands(plan, legacy):
    if plan.get("order") != ["a", "b", "b", "a"]:
        raise ValueError("only prospectively balanced diagnostics are supported")
    if not 0 <= plan["settle_seconds"] <= 60:
        raise ValueError("invalid cumulative budget/settling")
    if legacy and not 0 < plan["budget_seconds"] <= 3600:
        raise ValueError("invalid cumulative budget/settling")
    for arm in ("a", "b"):
        if not plan["commands"][arm] or not all(isinstance(s, str) for s in plan["commands"][arm]):
            raise ValueError("invalid command")
    if not isinstance(plan.get("stdout_sha256"), str):
        raise ValueError("commands plans register their stdout_sha256")


def pin_bytes(name, housed):
    """A registered input's bytes; under the housing only a regular file inside the source."""
    p = Path(name)
    if housed is not None:
        if p.is_absolute() or ".." in p.parts or p.is_symlink() or not p.is_file():
            raise ValueError(f"registered input {name} is not a regular file of the pin")
    return p.read_bytes()


def validate(plan, housed=None):
    if schema(plan) == 1:
        if plan["purpose"] not in ("protocol-demo", "diagnostic"):
            raise ValueError("only prospectively balanced diagnostics are supported")
        for key in ("batches", "rounds_per_batch", "warmups"):
            if type(plan[key]) is not int or not 1 <= plan[key] <= 100:
                raise ValueError(f"invalid finite {key}")
        _validate_commands(plan, legacy=True)
    else:
        errs = lifecycle().validate_registration(plan)
        if errs:
            raise ValueError("invalid registration: " + "; ".join(errs))
        modes = sum(k in plan for k in ("commands", "measure", "kernel_bench"))
        if modes != 1:
            raise ValueError(
                "a schema 2 plan registers exactly one of commands, measure or kernel_bench"
            )
        if "commands" in plan:
            _validate_commands(plan, legacy=False)
        elif "measure" in plan:
            measure_module()
        else:
            kerrs = kernel_bench_module().validate_kernel_bench(plan)
            if kerrs:
                raise ValueError("invalid kernel_bench: " + "; ".join(kerrs))
    for name, expected in plan.get("files", {}).items():
        if digest(pin_bytes(name, housed)) != expected:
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
        if row["identity"] != identity or row["index"] != i:
            raise ValueError("mixed identity or incomplete balanced unit")
        if "measure" in plan or "kernel_bench" in plan:
            if not isinstance(row.get("samples"), list) or not row["samples"]:
                raise ValueError("incomplete balanced unit")
        else:
            expected = plan["order"] * plan["rounds_per_batch"]
            if [r["arm"] for r in row["samples"]] != expected:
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
    if any(r.get("overran") for r in rows):
        raise ValueError("a batch overran batch_seconds: partial evidence only")
    if "measure" in plan:
        measure_module().verify_grid(plan, rows)
    elif "kernel_bench" in plan:
        kernel_bench_module().verify_grid(plan, rows)
    return rows


def host_identity(plan, pin, housed=None, plan_path=None):
    identity = {
        "pin": pin,
        "registration": registration_digest(plan),
        "host": platform.node(),
        "machine": platform.machine(),
        "kernel": platform.release(),
        "affinity": sorted(os.sched_getaffinity(0)),
        "python": sys.version,
    }
    if housed is not None:
        # the container's view: its affinity and executables, and the housing regime itself
        facts = housed.facts(relative_plan(plan_path), registration_digest(plan))
        identity["affinity"] = facts["affinity"]
        identity["housing"] = housed.regime_identity()
        if "commands" in plan:
            identity["executables"] = facts["executables"]
        return identity
    if "commands" in plan:
        identity["executables"] = {
            arm: digest(Path(shutil.which(command[0]) or command[0]).read_bytes())
            for arm, command in plan["commands"].items()
        }
    return identity


def attempt_stamp(attempt):
    recipe, _, stamp = (attempt or "").partition("/")
    if not recipe or not stamp or "/" in stamp:
        raise ValueError(f"bad attempt id {attempt!r}")
    return recipe, stamp


def bundle_dir(recipe, attempt, index, root=Path("target")):
    """target/<recipe>/<attempt stamp>-batch-NNNN: submit.sh names the run from this path."""
    return root / recipe / f"{attempt_stamp(attempt)[1]}-batch-{index:04d}"


def batch_receipt(row, plan, attempt, occupancy):
    """The receipts/<attempt>/batch-NNNN.json fields carried inside every bundle."""
    rec = {
        "attempt": attempt,
        "index": row["index"],
        "registration": row["identity"]["registration"],
        "completeness": "final" if row["index"] + 1 == plan["batches"] else "partial",
        "effort_seconds": row["effort_seconds"],
        "active_started_at": row.get("active_started_at"),
        "active_ended_at": row.get("active_ended_at"),
        "occupancy_seconds": round(occupancy, 3),
        "overran": bool(row.get("overran")),
    }
    if "allowance" in row:
        rec["allowance"] = row["allowance"]
    if schema(plan) == 2:
        rec["batch_seconds"] = plan["batch_seconds"]
    return rec


def publish_batch(
    state, plan, identity, row, attempt, recipe, prepared_at, root=Path("target"), housed=None
):
    """Archive one bundle (partial: its own batch; final: everything) and submit it."""
    index = row["index"]
    final = index + 1 == plan["batches"] and not row.get("overran")
    bundle = bundle_dir(recipe, attempt, index, root)
    bundle.parent.mkdir(parents=True, exist_ok=True)
    bundle.mkdir()
    names = (
        [p.name for p in sorted(state.glob("batch-*"))] + ["identity.json", "plan.json"]
        if final
        else [f"batch-{index:04d}.json", f"batch-{index:04d}.sha256"]
    )
    for name in names:
        shutil.copy(state / name, bundle / name)
    record = completeness(attempt, identity["registration"], index, plan["batches"])
    if row.get("overran"):
        record = {**record, "completeness": "partial", "overran": True}
    (bundle / "completeness.json").write_text(json.dumps(record, sort_keys=True))
    lines = [f"head {identity['pin']}"]
    lines += [
        f"{k} {v}" for k, v in sorted(roles(plan, identity["pin"]).items()) if k != "candidate"
    ]
    rc = roles(plan, identity["pin"]).get("candidate")
    if rc and rc != identity["pin"]:
        lines.append(f"registered-candidate {rc}")
    (bundle / "commits.txt").write_text("\n".join(lines) + "\n")
    outcome = (
        "COMPLETE registered grid"
        if final
        else (
            "OVERRAN batch_seconds; partial evidence only"
            if row.get("overran")
            else "PARTIAL balanced batch"
        )
    )
    if "allowance" in row and not row.get("overran"):
        outcome += "; this batch ran past batch_seconds with no other recipe waiting, so it stands"
    (bundle / "outcome.txt").write_text(f"{outcome}; no acceptance verdict\n")
    if housed is not None:
        (bundle / "housing.json").write_text(json.dumps(housed.regime(), indent=1, sort_keys=True))
    if final:
        verify(bundle, plan, identity)
        (bundle / "roles.json").write_text(json.dumps(roles(plan, identity["pin"]), sort_keys=True))
    occupancy = time.monotonic() - prepared_at
    (bundle / "batch_receipt.json").write_text(
        json.dumps(batch_receipt(row, plan, attempt, occupancy), sort_keys=True)
    )
    if housed is not None:
        # the toolchain as the container saw it, so bundle.sh never runs rustup or cargo here
        # (they would read the pin's toolchain file); commits.txt is already written
        (bundle / "toolchain.txt").write_text(housed.toolchain_record())
    subprocess.run(["bash", str(HERE / "bundle.sh"), str(bundle)], check=True)
    env = {**os.environ, "WORKSTATION_ATTEMPT": attempt}
    subprocess.run(
        ["bash", str(HERE / "submit.sh"), f"{bundle.resolve()}.tar.gz"],
        env=env,
        check=True,
        cwd=GIT_CWD,
    )


def measure(plan, index, spent, started, housed=None, plan_path=None):
    """One registered batch's samples (and regime facts for measure plans)."""
    if housed is not None:
        remaining = plan["budget_seconds"] - spent - (time.monotonic() - started)
        if remaining <= 0:
            raise ValueError("cumulative budget exhausted")
        return housed.measure(relative_plan(plan_path), registration_digest(plan), index, remaining)
    if "measure" in plan:
        remaining = plan["budget_seconds"] - spent - (time.monotonic() - started)
        if remaining <= 0:
            raise ValueError("cumulative budget exhausted")
        out = measure_module().measure_batch(plan, index, remaining)
        return out["samples"], out.get("machine")
    if "kernel_bench" in plan:
        remaining = plan["budget_seconds"] - spent - (time.monotonic() - started)
        if remaining <= 0:
            raise ValueError("cumulative budget exhausted")
        out = kernel_bench_module().measure_batch(plan, index, remaining)
        return out["samples"], out.get("machine")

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
    return [run(arm) for arm in plan["order"] * plan["rounds_per_batch"]], None


def load_plan(plan_path, housed):
    if housed is not None and (plan_path.is_symlink() or not plan_path.is_file()):
        raise ValueError(f"{plan_path} is not a regular file of the pin")
    return json.loads(plan_path.read_text())


def step(plan_path, state, pin, publish=True, attempt=None):
    global GIT_CWD
    housed = housing()
    if housed is not None:
        GIT_CWD = housed.repo
    plan = load_plan(plan_path, housed)
    validate(plan, housed)
    attempt = attempt or os.environ.get("WORKSTATION_ATTEMPT")
    recipe = plan_path.stem
    if publish:
        if not attempt:
            raise ValueError("cooperative publication needs the attempt (WORKSTATION_ATTEMPT)")
        if attempt_stamp(attempt)[0] != recipe:
            raise ValueError(f"attempt {attempt} is not of recipe {recipe}")
    if housed is not None:
        # (the exact-pin clone the host made; no git in a .git the container can write)
        head = housed.spec["pin"]
    else:
        head = subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip()
    if head != pin:
        raise ValueError("source pin changed")
    identity = host_identity(plan, pin, housed, plan_path)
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
        # the plan as registered, key order kept: the digest is over canonical (sorted) JSON,
        # so nothing may depend on object key order, but the persisted copy never reorders it
        save(state / "plan.json", plan, sort_keys=False)
    rows = records(state, plan, identity)
    if (state / "inflight").exists() or (state / "complete").exists():
        raise ValueError("attempt already complete or interrupted; no retry")
    if any(r.get("overran") for r in rows):
        raise ValueError("a batch overran batch_seconds; the attempt has ended")
    if len(rows) >= plan["batches"]:
        raise ValueError("publication/finalization recovery required; no measurement retry")
    if not fresh:
        resume = json.loads((state.parent / "resumable").read_text())
        if resume != {"pin": pin, "next": len(rows)}:
            raise ValueError("missing or reset progress")
    if publish:
        archived = archived_batches(attempt)
        if archived != len(rows):
            raise ValueError(
                f"{archived} batch(es) of {attempt} are archived but {len(rows)} are local: "
                "recover (--recover) or publish them; never measure again"
            )
    if "measure" in plan or "kernel_bench" in plan:
        # build the harness from this checkout (the dispatched pin) before measuring; a failed
        # build ends the step before the batch is in flight, so nothing is half-measured, and
        # the batch stays resumable (at batch 0 as at any later batch): a transient build
        # failure is retried by a later step, never measured as anything
        mod = measure_module() if "measure" in plan else kernel_bench_module()
        prepare = getattr(mod, "prepare_batch", None)  # (a fixture may have none)
        if housed is not None:  # the pin's own procedure decides, inside the container
            prepare = lambda plan: housed.prepare(
                relative_plan(plan_path), registration_digest(plan)
            )  # noqa: E731
        if prepare is not None:
            try:
                prepare(plan)
            except Exception:
                if fresh:  # a resumed batch's marker is still in place
                    save(state.parent / "resumable", {"pin": pin, "next": len(rows)})
                raise
    (state.parent / "resumable").unlink(missing_ok=True)
    index = len(rows)
    save(state / "inflight", {"index": index, "identity": identity})
    spent = sum(r["effort_seconds"] for r in rows)
    active_started_at = utc()
    started = time.monotonic()
    samples, machine = measure(plan, index, spent, started, housed, plan_path)
    effort = time.monotonic() - started
    if spent + effort > plan["budget_seconds"]:
        raise ValueError("cumulative budget exhausted")
    row = {
        "identity": identity,
        "index": index,
        "samples": samples,
        "effort_seconds": effort,
        "active_started_at": active_started_at,
        "active_ended_at": utc(),
    }
    if machine is not None:
        row["machine"] = machine
    # A batch is never interrupted at its bound. One that ran past batch_seconds while another
    # recipe was waiting for the machine (or when that cannot be told) is archived as partial
    # evidence and ends the attempt. With nothing waiting it held the machine from no one: it
    # counts as a complete batch, the excess recorded (owner rule, frontier/OPERATIONS.md).
    if schema(plan) == 2 and effort > plan["batch_seconds"]:
        waiting, entries = others_waiting()
        row["allowance"] = {
            "batch_seconds": plan["batch_seconds"],
            "effort_seconds": round(effort, 3),
            "others_waiting": waiting,
            "entries": entries,
        }
        if waiting != "none":
            row["overran"] = True
    prepared_at = time.monotonic()
    path = state / f"batch-{index:04d}.json"
    save(path, row)
    with (state / f"batch-{index:04d}.sha256").open("x") as out:
        out.write(digest(path.read_bytes()))
        out.flush()
        os.fsync(out.fileno())
    # Archive before permitting another batch. A lost publication is recovery,
    # never a fresh run. Partial bundles carry no final evidence receipt.
    if publish:
        root = Path(housed.staging) / "published" if housed is not None else Path("target")
        publish_batch(state, plan, identity, row, attempt, recipe, prepared_at, root, housed=housed)
    (state / "inflight").unlink()
    if row.get("overran"):
        print(
            f"cooperative: batch {index:04d} overran batch_seconds; attempt ended", file=sys.stderr
        )
        return OVERRAN
    if index + 1 == plan["batches"]:
        verify(state, plan, identity)
        save(
            state / "complete",
            {"outcome": "registered grid complete; no performance verdict"},
        )
        return 0
    save(state.parent / "resumable", {"pin": pin, "next": index + 1})
    return 75


# ---------------------------------------------------------------- recovery


def archived_batches(attempt, ref="refs/remotes/origin/evidence"):
    """How many batch receipts origin's evidence branch holds for `attempt` (read now).

    Unreadable is an error (progress unknown), never zero; a remote without an evidence
    branch yet holds none."""
    remote = os.environ.get("EVIDENCE_REMOTE", "origin")
    head = subprocess.run(
        ["git", "ls-remote", remote, "refs/heads/evidence"],
        capture_output=True,
        text=True,
        check=False,
        cwd=GIT_CWD,
    )
    if head.returncode:
        raise ValueError(f"cannot read {remote}'s evidence branch; archived progress unknown")
    if not head.stdout.strip():
        return 0
    fetched = subprocess.run(
        ["git", "fetch", "-q", remote, f"+refs/heads/evidence:{ref}"],
        capture_output=True,
        check=False,
        cwd=GIT_CWD,
    )
    if fetched.returncode:
        raise ValueError(f"cannot fetch {remote}'s evidence branch; archived progress unknown")
    p = subprocess.run(
        ["git", "ls-tree", "--name-only", ref, f"receipts/{attempt}/"],
        capture_output=True,
        text=True,
        check=False,
        cwd=GIT_CWD,
    )
    if p.returncode:
        raise ValueError(f"cannot list {ref}; archived progress unknown")
    return sum(1 for n in p.stdout.split() if Path(n).name.startswith("batch-"))


def _git(*args, binary=False):
    p = subprocess.run(["git", *args], capture_output=True, check=False, cwd=GIT_CWD)
    if p.returncode:
        raise ValueError(
            f"git {' '.join(args[:2])} failed: {p.stderr.decode(errors='replace').strip()[:200]}"
        )
    return p.stdout if binary else p.stdout.decode()


def recover(plan_path, state, pin, attempt, ref="refs/remotes/origin/evidence", fetch=True):
    """Rebuild lost local progress from the attempt's archived batch bundles; never measure.

    Each batch-NNNN.json receipt names its archived bundle and digest; the bundle must match
    that digest, hold exactly that batch, its own checksum and this registration, and its
    recorded host regime must be this machine's now. Batches resume at the next index with the
    original cumulative effort; anything that does not re-establish exactly is refused (the
    attempt stays recovery-required)."""
    global GIT_CWD
    housed = housing()
    if housed is not None:
        GIT_CWD = housed.repo
    plan = load_plan(plan_path, housed)
    validate(plan, housed)
    identity = host_identity(plan, pin, housed, plan_path)
    if fetch:
        subprocess.run(
            ["git", "fetch", "-q", "origin", f"+refs/heads/evidence:{ref}"],
            capture_output=True,
            check=False,
            cwd=GIT_CWD,
        )
    base = f"receipts/{attempt}"
    names = _git("ls-tree", "--name-only", f"{ref}:{base}").split()
    started = json.loads(_git("show", f"{ref}:{base}/started.json"))
    if started.get("pin") != pin or started.get("registration") not in (
        None,
        identity["registration"],
    ):
        raise ValueError("the attempt names another pin or registration")
    if "evidence.json" in names or "ended.json" in names or "suspended.json" in names:
        raise ValueError("the attempt is not resumable (ended, evidenced or suspended)")
    if (state / "inflight").exists():
        raise ValueError("an interrupted measurement stays interrupted; no retry")
    batches = sorted(n for n in names if n.startswith("batch-"))
    if not batches:
        raise ValueError("no archived batch to recover from")
    rows = []
    for i, name in enumerate(batches):
        if name != f"batch-{i:04d}.json":
            raise ValueError(f"missing batch receipt {i:04d}")
        rec = json.loads(_git("show", f"{ref}:{base}/{name}"))
        if (
            rec.get("index") != i
            or rec.get("registration") != identity["registration"]
            or rec.get("overran")
        ):
            raise ValueError(f"batch receipt {i:04d} does not resume this registration")
        raw = _git("cat-file", "blob", f"{ref}:{rec['bundle']}", binary=True)
        if digest(raw) != rec.get("sha256"):
            raise ValueError(f"archived bundle for batch {i:04d} does not match its receipt digest")
        member = f"batch-{i:04d}"
        files = {}
        with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
            for m in tf.getmembers():
                n = Path(m.name).name
                if m.isfile() and n in (f"{member}.json", f"{member}.sha256", "completeness.json"):
                    files[n] = tf.extractfile(m).read()
        data = files.get(f"{member}.json")
        if data is None or files.get(f"{member}.sha256", b"").decode() != digest(data):
            raise ValueError(f"archived batch {i:04d} is missing or corrupt")
        comp = json.loads(files.get("completeness.json") or b"{}")
        if (
            comp.get("attempt") != attempt
            or comp.get("batch") != i
            or comp.get("completeness") != "partial"
        ):
            raise ValueError(f"archived batch {i:04d} is not a partial batch of {attempt}")
        row = json.loads(data)
        if row.get("identity") != identity:
            raise ValueError("changed registration or host regime; recovery refused")
        rows.append((member, data))
    state.mkdir(parents=True, exist_ok=True)
    have = sorted(state.glob("batch-*.json"))
    if have and [p.name for p in have] != [f"{m}.json" for m, _ in rows[: len(have)]]:
        raise ValueError("local progress disagrees with the archived batches")
    for path in have:
        i = int(path.stem.split("-")[1])
        if path.read_bytes() != rows[i][1]:
            raise ValueError("local progress disagrees with the archived batches")
    for name, value in (("identity.json", identity), ("plan.json", plan)):
        if (state / name).exists():
            if json.loads((state / name).read_text()) != value:
                raise ValueError("changed registration or host regime; recovery refused")
        else:
            save(state / name, value, sort_keys=name != "plan.json")
    for member, data in rows[len(have) :]:
        with (state / f"{member}.json").open("xb") as out:
            out.write(data)
        (state / f"{member}.sha256").write_text(digest(data))
    records(state, plan, identity)
    resumable = state.parent / "resumable"
    resumable.unlink(missing_ok=True)
    save(resumable, {"pin": pin, "next": len(rows)})
    receipt = state.parent / "receipt"
    if not receipt.exists():
        receipt.write_text(f"{attempt} {started.get('started_at', '')}\n")
    return len(rows)


def verify_bundle(tarball):
    """A final bundle's own complete registered grid (submit.sh, before any evidence receipt)."""
    import tempfile

    with tempfile.TemporaryDirectory() as tmp:
        with tarfile.open(tarball, mode="r:gz") as tf:
            for m in tf.getmembers():
                if (
                    not (m.isfile() or m.isdir())
                    or m.name.startswith("/")
                    or ".." in Path(m.name).parts
                ):
                    raise ValueError(f"unsafe bundle member {m.name!r}")
            try:
                tf.extractall(tmp, filter="data")
            except TypeError:  # an interpreter without extraction filters; members checked above
                tf.extractall(tmp)
        roots = [p for p in Path(tmp).iterdir() if p.is_dir()]
        if len(roots) != 1:
            raise ValueError("a bundle has exactly one top directory")
        root = roots[0]
        comp = json.loads((root / "completeness.json").read_text())
        plan = json.loads((root / "plan.json").read_text())
        identity = json.loads((root / "identity.json").read_text())
        if comp.get("completeness") != "final" or comp.get("registration") != registration_digest(
            plan
        ):
            raise ValueError("not a final bundle of its registered plan")
        rows = verify(root, plan, identity)
        return {
            "batches": len(rows),
            "registration": identity["registration"],
            "roles": roles(plan, identity["pin"]),
        }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("plan", type=Path, nargs="?")
    parser.add_argument("state", type=Path, nargs="?")
    parser.add_argument("pin", nargs="?")
    parser.add_argument(
        "--verify-bundle",
        metavar="TARBALL",
        help="verify a final bundle's complete registered grid (bench/submit.sh)",
    )
    parser.add_argument(
        "--verify", action="store_true", help="read-only complete-grid verification"
    )
    parser.add_argument(
        "--recover",
        metavar="ATTEMPT",
        help="rebuild lost local progress of ATTEMPT from its archived batch bundles (no measurement)",
    )
    args = parser.parse_args()
    if args.verify_bundle:
        try:
            print(json.dumps(verify_bundle(args.verify_bundle), sort_keys=True))
        except (ValueError, OSError, KeyError, tarfile.TarError) as exc:
            print(f"cooperative: final bundle refused: {exc}", file=sys.stderr)
            return 1
        return 0
    if not (args.plan and args.state and args.pin):
        parser.error("plan, state and pin are required")
    if args.verify:
        identity = json.loads((args.state / "identity.json").read_text())
        if identity["pin"] != args.pin:
            raise ValueError("wrong evidence pin")
        verify(args.state, json.loads(args.plan.read_text()), identity)
        print("complete registered grid; no performance verdict")
        return 0
    if args.recover:
        try:
            n = recover(args.plan, args.state, args.pin, args.recover)
        except (ValueError, OSError, KeyError) as exc:
            print(f"cooperative: recovery refused: {exc}", file=sys.stderr)
            return 1
        print(f"recovered {n} archived batch(es); the same attempt resumes at batch {n:04d}")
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
