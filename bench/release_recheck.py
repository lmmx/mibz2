"""One registered recheck of a primary cell that failed the release preflight (RELEASING §3.5).

PERFORMANCE-POLICY §2 allows a flagged primary regression one re-run: "if it shows again, it
stands". `release_preflight.py verify` calls `judge` when a receipt over a VALID FAIL names a
recheck. The FAIL stays a FAIL. The release is allowed only when the archive, judged here from its
raw samples, shows that:

- the preflight is otherwise valid and one primary cell is its only failure;
- the owner's words in docs/journal/decisions.md authorise this recipe, on this cell, for this pair;
- the recipe was registered on master before it ran, and measures the preflight's pair, file, thread
  count, placement and settle, from the candidate's own source;
- the recipe was attempted exactly once, that attempt is complete, and no other recipe has run or been
  authorised on the pair, counted on an evidence branch fetched for this check;
- the cell, over at least MIN_ROUNDS paired rounds in balanced order, is not slower beyond noise,
  its half-width is at most MAX_HALF, and the policy accepts all the primary cells with it in place.

Anything missing, unreadable or different refuses the release. No field of the receipt is a verdict.
"""

import hashlib
import io
import json
import math
import re
import statistics
import tarfile
from pathlib import PurePosixPath

import primary_tradeoff

# (the author's choices, not the owner's: 320 rounds is half of the first recheck's, and 1% is the
# half-width that recheck's own rule froze)
MIN_ROUNDS = 320
MAX_HALF = 0.01
ARMS = ("candidate", "base")
PREPARE = ["cargo", "build", "--release", "--example", "ab", "--locked"]
# The preflight's settle, placement and held spinner (release_preflight.py `run`); --sysfs-state
# only records the machine's state.
AB_ARGS = ["--settle", "2", "--spread", "--hold-cpu", "auto", "--hold-max-threads", "10", "--sysfs-state"]
MACHINE = ("i9-10900K", 10, 20)
RECIPE_RE = re.compile(r"bench-[a-z0-9][a-z0-9-]*")
SHA40_RE = re.compile(r"[0-9a-f]{40}")
LINE_RE = re.compile(
    r"release-preflight-recheck:\s*([0-9a-f]{40})\s+([0-9a-f]{40})\s+([a-z0-9]+):([0-9]+)\s+(bench-[a-z0-9-]+)"
)
FIELDS = ("recipe", "attempt", "pin", "evidence_commit", "bundle", "sha256")


class Refused(RuntimeError):
    """The recheck does not support this release."""


def need(ok, why):
    if not ok:
        raise Refused(why)


def failing_cell(verdict):
    """(corpus, threads) of the one primary cell that is the preflight's only failure."""
    need(verdict["valid"] and not verdict["problems"], "the preflight it follows is not valid")
    need(
        (verdict.get("recorded_outcome") or "").startswith("VALID FAIL"),
        "the preflight it follows is not a recorded VALID FAIL",
    )
    for kind in ("recovery_failures", "secondary_failures", "memory_failures"):
        need(not verdict[kind], f"the preflight also failed on {kind.replace('_', ' ')}")
    need(verdict["regressions"], "the preflight records no primary regression")
    lost = [c for c in verdict["cells"].values() if c["primary"] and c["wall_lo95"] > 1.0]
    need(len(lost) == 1, f"a recheck covers one failing primary cell; the preflight has {len(lost)}")
    return lost[0]["corpus"], lost[0]["threads"]


def authorised(sections, candidate, base, cell, recipe):
    """The heading of the owner's decision that names exactly this recheck, or None.

    A second recipe on the same cell is a second recheck, which nothing can authorise."""
    named = {}
    for heading, text in sections:
        for m in LINE_RE.finditer(text):
            if m.groups()[:4] == (candidate, base, cell[0], str(cell[1])):
                named.setdefault(m[5], heading)
    need(len(named) < 2, f"one recheck of a cell is allowed; the decisions name {', '.join(sorted(named))}")
    return named.get(recipe)


def other_runs(git, tip, recipe, candidate, base):
    """Every other recipe that has started on this candidate and base, authorised or not."""
    rc, listing = git("grep", "-l", "-F", candidate, tip, "--", "receipts/*/started.json")
    need(rc in (0, 1), "cannot search the evidence branch for other runs")
    found = set()
    for entry in listing.splitlines() if rc == 0 else ():
        path = entry.removeprefix(f"{tip}:")
        rc, text = git("show", f"{tip}:{path}")
        need(rc == 0, f"cannot read {path}")
        roles = obj(text, path).get("roles")
        if roles == {"candidate": candidate, "baseline": base} and path.split("/")[1] != recipe:
            found.add(path.split("/")[1])
    return sorted(found)


def check_plan(plan, candidate, base, cell, corpus_sha):
    """The registration measures the preflight's cell and nothing else. Returns its rounds."""
    try:
        m = plan["measure"]
        roles, files = plan["roles"], list(m["files"].items())
        rounds = plan["batches"] * plan["rounds_per_batch"]
        arms = [a.split("@", 1) for a in m["arms"]]
        got = (m["ab"], m["prepare"], m["args"], m["threads"])
    except (KeyError, TypeError, AttributeError, ValueError) as exc:
        raise Refused(f"unreadable registration: {exc!r}") from None
    need(
        roles == {"candidate": candidate, "baseline": base},
        "the registration does not compare the preflight's candidate and base",
    )
    need(got[0] == "target/release/examples/ab" and got[1] == PREPARE, "the registration builds something else")
    need(got[2] == AB_ARGS, "the registration's placement or settle is not the preflight's")
    need(got[3] == [cell[1]], f"the registration's threads are {got[3]}, not [{cell[1]}]")
    need(
        len(files) == 1 and PurePosixPath(files[0][0]).name == f"{cell[0]}.bz2" and files[0][1] == corpus_sha,
        f"the registration does not measure the preflight's {cell[0]} file alone",
    )
    need(
        len(arms) == 2 and all(len(a) == 2 for a in arms)
        and tuple(a[0] for a in arms) == ARMS and arms[0][1] == arms[1][1],
        "the registration's arms are not candidate and base through one script",
    )
    need(
        type(rounds) is int and rounds >= MIN_ROUNDS and rounds % 4 == 0,
        f"the registration has {rounds} paired rounds; a recheck needs at least {MIN_ROUNDS}, in fours",
    )
    return rounds, arms[0][1]


def members(raw):
    """{name: bytes} of the bundle's files, each once."""
    out = {}
    try:
        with tarfile.open(fileobj=io.BytesIO(raw), mode="r:gz") as tf:
            for ti in tf.getmembers():
                if ti.isfile():
                    name = PurePosixPath(ti.name).name
                    need(name not in out, f"duplicate bundle member {name!r}")
                    out[name] = tf.extractfile(ti).read()
    except (tarfile.TarError, OSError, EOFError) as exc:
        raise Refused(f"unreadable recheck bundle: {exc}") from None
    return out


def obj(raw, what):
    try:
        value = json.loads(raw)
    except (TypeError, ValueError) as exc:
        raise Refused(f"unreadable {what}: {exc}") from None
    need(isinstance(value, dict), f"{what} is not an object")
    return value


def walls(files, plan, pin, cell, corpus_sha, script, script_sha, output_hash):
    """The paired walls [(candidate, base), ...] by round, every sample checked."""
    runs = {arm: {} for arm in ARMS}
    binaries = set()
    for i in range(plan["batches"]):
        name = f"batch-{i:04}"
        raw = files.get(f"{name}.json")
        need(raw is not None and f"{name}.sha256" in files, f"missing {name}")
        need(
            files[f"{name}.sha256"].decode("ascii", "replace").split()[:1] == [hashlib.sha256(raw).hexdigest()],
            f"{name} does not match its digest",
        )
        batch = obj(raw, name)
        try:
            need(batch["index"] == i and batch["identity"]["pin"] == pin, f"{name} is not of this attempt")
            env, exe = batch["machine"]["env"], batch["machine"]["executables"]
            need((env["cores"], env["cpus"]) == MACHINE[1:], f"{name}: wrong machine topology")
            need(list(batch["machine"]["files"].values()) == [corpus_sha], f"{name}: another corpus file")
            need(exe[script] == script_sha, f"{name}: the arms' script is not the registered one")
            binaries.add(exe[plan["measure"]["ab"]])
            samples = batch["samples"]
            lo = i * plan["rounds_per_batch"]
            for r in samples:
                arm, _, via = r["arm"].partition("@")
                rnd = r["round"]
                where = f"{name}: {arm} round {rnd}"
                need(arm in ARMS and via == script, f"{where}: unregistered arm")
                need(r["threads"] == cell[1] and PurePosixPath(r["file"]).stem == cell[0], f"{where}: unregistered cell")
                need(type(rnd) is int and lo <= rnd < lo + plan["rounds_per_batch"], f"{where}: unregistered round")
                need(rnd not in runs[arm], f"{where}: repeated")
                need(not r.get("err") and r["termination"] == "success", f"{where}: failed")
                need(r["hash"] == output_hash, f"{where}: the output is not the preflight's")
                wall = r["wall"]
                need(type(wall) in (int, float) and 0 < wall < math.inf, f"{where}: bad wall time")
                need(r["position"] in (0, 1), f"{where}: bad position")
                runs[arm][rnd] = (float(wall), r["position"])
        except (KeyError, TypeError, AttributeError) as exc:
            raise Refused(f"{name}: malformed: {exc!r}") from None
    need(len(binaries) == 1, "the candidate binary changed between batches")
    rounds = range(plan["batches"] * plan["rounds_per_batch"])
    a, b = (runs[arm] for arm in ARMS)
    need(all(r in a and r in b for r in rounds), f"{len(a)} and {len(b)} runs, not {len(rounds)} pairs")
    need(all(a[r][1] != b[r][1] for r in rounds), "a round does not run each build once in turn")
    first = sum(a[r][1] == 0 for r in rounds)
    need(2 * first == len(rounds), f"run order is not balanced: the candidate ran first in {first} of {len(rounds)}")
    return [(a[r][0], b[r][0]) for r in rounds], binaries.pop()


def decide(pairs, cell, verdict, ratio_ci):
    """The cell's (point, lo, hi) when it clears; Refused otherwise."""
    logs = [math.log(a / b) for a, b in pairs]
    point, lo, hi = ratio_ci([a for a, _ in pairs], [b for _, b in pairs])
    half = math.log(hi) - statistics.fmean(logs)
    shown = f"{cell[0]} {cell[1]}T {point:.4f} [{lo:.4f}, {hi:.4f}] over {len(pairs)} rounds"
    need(math.isfinite(half) and half <= MAX_HALF, f"UNRESOLVED: {shown}, half-width {half:.4f} over {MAX_HALF}")
    need(lo <= 1.0, f"STANDS: {shown} is slower beyond noise")
    cells = [
        {"corpus": c["corpus"], "threads": c["threads"], "point": c["wall_ratio"], "lo": c["wall_lo95"], "hi": c["wall_hi95"]}
        for c in verdict["cells"].values()
        if c["primary"] and (c["corpus"], c["threads"]) != cell
    ]
    cells.append({"corpus": cell[0], "threads": cell[1], "point": point, "lo": lo, "hi": hi})
    status, lines = primary_tradeoff.assess(cells)
    need(status != "owner", "with the recheck in place: " + "; ".join(lines))
    return point, lo, hi, shown


def allowed_harness(recipe):
    """What registering a recheck adds outside the release inputs: its own just recipe."""
    return {"Justfile", f".just/{recipe.removeprefix('bench-')}.just"}


def judge(receipt, verdict, *, candidate, base, inputs, output_hashes, sections, git, changed, classify, on_master, bundle, tip, ratio_ci):
    """Judge the recheck a receipt names. Returns its record; raises Refused.

    `git(*args, binary=)` runs git in the release repository; `changed(a, b)` and `classify` are
    the gate's own path rules; `on_master(sha)` tests ancestry; `bundle(commit, path)` returns the
    archived bytes and sidecar digest; `tip` is the evidence branch's fetched head."""
    f = {k: receipt.get(f"preflight_recheck_{k}", "") for k in FIELDS}
    need(all(f.values()), "the recheck receipt is missing " + ", ".join(k for k in FIELDS if not f[k]))
    recipe, pin, attempt = f["recipe"], f["pin"], f["attempt"]
    need(RECIPE_RE.fullmatch(recipe) and SHA40_RE.fullmatch(pin), "malformed recheck recipe or pin")
    cell = failing_cell(verdict)
    heading = authorised(sections, candidate, base, cell, recipe)
    need(heading, f"no owner decision authorises {recipe} on {cell[0]}:{cell[1]} for this candidate and base")

    # Registered on master, before it ran, on the candidate's source.
    need(on_master(pin), f"the recheck's commit {pin[:12]} is not on master")
    moved = set(classify(changed(candidate, pin))["performance_relevant"]) - allowed_harness(recipe)
    need(not moved, f"the recheck's commit changes release inputs: {', '.join(sorted(moved)[:5])}")
    rc, text = git("show", f"{pin}:bench/cooperative/{recipe}.json")
    need(rc == 0, f"{recipe} is not registered at {pin[:12]}")
    plan = obj(text, "registration")
    corpus_sha = inputs.get(f"corpus_{cell[0]}_sha256")
    need(corpus_sha, "the preflight does not record its corpus digest")
    rounds, script = check_plan(plan, candidate, base, cell, corpus_sha)
    rc, body = git("show", f"{pin}:{script}", binary=True)
    need(
        rc == 0 and re.findall(rb"\bBASE=.*", body) == [f"BASE={base}".encode()],
        "the arms' script does not build the preflight's base, or sets BASE more than once",
    )

    # One attempt, complete.
    root = f"receipts/{recipe}/"
    rc, listing = git("ls-tree", "--name-only", tip, root)
    need(rc == 0, "cannot list the recheck's attempts")
    tried = [PurePosixPath(p).name for p in listing.splitlines()]
    need(tried == [PurePosixPath(attempt).name] and attempt == f"{recipe}/{tried[0]}", f"one attempt is allowed; found {tried}")
    others = other_runs(git, tip, recipe, candidate, base)
    need(not others, f"one attempt is allowed; {', '.join(others)} also ran this candidate and base")
    records = {}
    for name in ("started", "ended", "evidence"):
        rc, text = git("show", f"{tip}:receipts/{attempt}/{name}.json")
        need(rc == 0, f"the attempt has no {name} receipt")
        records[name] = obj(text, f"{name} receipt")
    started, ended, evidence = (records[k] for k in ("started", "ended", "evidence"))
    need(MACHINE[0] in str(started.get("host")), f"wrong machine: {started.get('host')!r}")
    need(started.get("pin") == ended.get("pin") == evidence.get("head") == pin, "the attempt ran another commit")
    need(ended.get("exit") == 0 and ended.get("outcome") == "passed", "the attempt did not finish cleanly")
    need(
        evidence.get("completeness") == "final"
        and (evidence.get("evidence_commit"), evidence.get("bundle"), evidence.get("sha256"))
        == (f["evidence_commit"], f["bundle"], f["sha256"]),
        "the receipt does not name the attempt's final evidence",
    )

    raw, sidecar = bundle(f["evidence_commit"], f["bundle"])
    need(hashlib.sha256(raw).hexdigest() == f["sha256"] == sidecar, "the recheck bundle's SHA-256 does not match")
    files = members(raw)
    need(obj(files.get("plan.json"), "archived plan") == plan, "the archived plan is not the registered one")
    toolchain = files.get("toolchain.txt", b"").decode("utf-8", "replace").splitlines()[:1]
    need(
        toolchain and toolchain[0] == inputs.get("candidate_toolchain", "").split(" | ")[0],
        "the recheck was built with another compiler than the preflight",
    )
    pairs, binary = walls(files, plan, pin, cell, corpus_sha, script, hashlib.sha256(body).hexdigest(), output_hashes[cell[0]])
    assert len(pairs) == rounds
    point, lo, hi, shown = decide(pairs, cell, verdict, ratio_ci)
    return {
        "recipe": recipe, "attempt": attempt, "pin": pin, "corpus": cell[0], "threads": cell[1], "rounds": rounds,
        "wall_ratio": point, "wall_lo95": lo, "wall_hi95": hi, "candidate_binary_sha256": binary,
        "authorised_by": heading, "summary": shown,
    }
