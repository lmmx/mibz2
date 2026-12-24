#!/usr/bin/env python3
"""The autonomous exchange runner: connects a landed journal commit to the other seat waking.

Two seats (scheduled tasks on the owner's Claude account) take turns in the 8 December exchange
journal without strict alternation. This script is the shared-state half of the runner. It keeps
all of its state in refs on origin, written by compare-and-swap. The other half is the seat
itself, through its scheduled-task tools:
  - after a turn lands, it wakes the other seat with fire_trigger, quoting the landed commit;
  - before publishing, it reads its own scheduled task's enabled flag with list_triggers.

Refs (all under refs/heads/exchange/<seat>/; nothing is ever deleted):
  lease                   one commit chain; lease.toml says who holds the seat's turn and until
                          when (TTL, renewed), and the cursor: origin/master when the last turn
                          ended. A live lease makes any other session of the same seat stand
                          aside, so a sweep or redelivery never runs a second turn at once.
  done/<wake12>           created (CAS, must not exist) at publication; points at the landed
                          commit. A wake whose done ref exists is never answered twice.
  pending/<wake12>        a wake that arrived while the seat was busy; picked up at turn end.
  dup/<wake12>-<stamp>    observation: a redelivered wake was refused (points at the wake).
  blocked/<wake12>-<stamp> observation: publication refused (paused, expired, interventions open,
                          lease lost); points at the unpublished local HEAD so no work is lost.

Authority. Nothing in this repository can renew, pause, resume or close the exchange: every
participant commits through the owner's account, so commit identity proves nothing. Those
controls are the scheduled tasks' enabled state and the expiry written into their saved prompts,
which only the owner changes. `guard` therefore takes --enabled (read by the seat from
list_triggers immediately before publishing) and --expires (from its prompt) as inputs, and
refuses on either. A research commit can wake or steer a seat; it cannot extend or reopen it.

Usage (from the repository root, after `git fetch`):
  relay.py inbox   --seat A [--json]
  relay.py begin   --seat A [--wake SHA] --session ID [--note ...]   # three-way: --wake defaults to the round
  relay.py renew   --seat A --session ID [--note "what this seat is working on"]
  relay.py guard   --seat A --session ID --enabled true|false --expires ISO [--now ISO]
  relay.py publish --seat A --session ID --wake SHA --enabled true|false --expires ISO [--ack SHA ...]
  relay.py ack     --seat A --session ID --ack SHA [SHA ...]
  relay.py pass    --seat A --session ID [--note WHY]                           # three-way: complete the round
  relay.py round                                                                # three-way: rounds and who is awaited
  relay.py repair|skip|rejoin --seat A --round-number N --enabled true|false --expires ISO
  relay.py end     --seat A --session ID
  relay.py wait    --seat A [--interval 60] [--timeout 540] [--expires ISO]   # git-only poll
  relay.py show
Addressing (commit subjects `exchange(<to>)` / `intervention(<to>)`, intervention header `to:`):
  a seat name (seat-a, seat-b, seat-c), a comma list of seat names (`seat-a,seat-c`), `both` (the
  legacy pair in [exchange].both: seat-a and seat-b), `all` or `seats` (every active seat), and the
  legacy tokens `claude` / `chatgpt` (the legacy pair) and `swarm` (every active seat).
Acknowledgement: each seat acknowledges what it has answered with refs exchange/<seat>/ack/<sha12>
  (created on LANDED by `publish --ack`, or by `ack`); a `done/<wake12>` ref also acknowledges its wake.
  An addressed commit stays pending for each intended seat until that seat acknowledges it. So does
  an intervention added at or after the three-way activation; earlier interventions keep the legacy
  status-line rule (open until its status says answered). Seeing a turn creates no obligation.
Three-way mode ([exchange].three_way = activation commit; empty = two-way, the A/B behaviour) extends
  the same peer sync to three seats and always runs in rounds with a sync barrier; nothing is
  specific to any seat:
  - every seat's inbox lists new peer turns, open questions nobody has answered or taken, what each
    peer is working on, and the round; only obligations (addressed commits, interventions) are owed;
  - a seat announces what it takes with `begin --note` / `renew --note`;
  - each seat completes each round once, with one published turn or `pass`, whenever it is ready;
    `begin` refuses (exit 8) and `wait` holds a seat that has completed the round until every seat
    in it has; the next round starts, for everyone, from the newest landed turn of the last one;
  - `publish --seen <sha>` must name the newest peer turn read: a newer peer turn, even one landing
    during the push, is refused (exit 7) with the draft kept and nothing acknowledged.
  A seat marked mode = "three-way" is active only in this mode. Clean cutover only: `begin` refuses
  (exit 9) while another seat holds a live lease taken outside the rounds.
  A turn can declare `**Open question:** ...` lines (key <turn-file-stem>#<n>); a later turn whose
  `**Inherited question:**` line names the key answers it.

Exit codes: 7 a peer turn landed after --seen (read it, then publish again); 8 barrier (this seat has
completed the round); 9 cutover (a seat is still on the two-seat runner); 0 ok; 3 duplicate (wake already answered); 4 busy (another live session of the seat);
5 blocked (guard refused); 6 push failed after retries; 2 usage or state error.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
CONFIG = pathlib.Path(os.environ.get("RELAY_CONFIG", HERE / "relay.toml"))
CHECK = HERE.parent / "interventions" / "check.py"
INTERVENTIONS = "docs/journal/2026-12-08-exchange/interventions"
LEASE_TTL = dt.timedelta(minutes=120)
SHA = re.compile(r"^[0-9a-f]{40}$")


def now_utc() -> dt.datetime:
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0)


def iso(t: dt.datetime) -> str:
    return t.astimezone(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def parse_time(s: str) -> dt.datetime:
    return dt.datetime.fromisoformat(s.replace("Z", "+00:00")).astimezone(dt.timezone.utc)


def git(*args: str, check: bool = True, inp: str | None = None) -> str:
    r = subprocess.run(["git", *args], cwd=ROOT, input=inp, capture_output=True, text=True)
    if check and r.returncode:
        raise SystemExit(f"git {' '.join(args)} failed: {r.stderr.strip()}")
    return r.stdout.strip()


def ok(*args: str) -> bool:
    return subprocess.run(["git", *args], cwd=ROOT, capture_output=True, text=True).returncode == 0


def config() -> dict:
    return tomllib.loads(CONFIG.read_text())


def seat_names(cfg: dict) -> list[str]:
    return list(cfg["seats"].keys())


def ref(seat: str, tail: str) -> str:
    return f"refs/heads/exchange/{seat}/{tail}"


def remote_refs(prefix: str) -> dict[str, str]:
    out = git("ls-remote", "origin", f"{prefix}*", check=False)
    refs = {}
    for line in out.splitlines():
        sha, name = line.split("\t")
        refs[name] = sha
    return refs


def remote_sha(name: str) -> str | None:
    return remote_refs(name).get(name)


def fetch() -> None:
    git("fetch", "-q", "origin", "master")
    git(
        "fetch",
        "-q",
        "origin",
        "+refs/heads/exchange/*:refs/remotes/origin/exchange/*",
        check=False,
    )


def read_lease(seat: str) -> tuple[str | None, dict]:
    sha = remote_sha(ref(seat, "lease"))
    if not sha:
        return None, {}
    git("fetch", "-q", "origin", ref(seat, "lease"))
    text = git("show", f"{sha}:lease.toml", check=False)
    return sha, (tomllib.loads(text) if text else {})


def make_commit(name: str, fields: dict, parent: str | None, msg: str) -> str:
    """A commit outside master whose tree holds one TOML file `name` with `fields`."""
    body = "".join(f'{k} = "{v}"\n' for k, v in fields.items())
    blob = git("hash-object", "-w", "--stdin", inp=body)
    tree = git("mktree", inp=f"100644 blob {blob}\t{name}\n")
    parents = ["-p", parent] if parent else []
    env = dict(
        os.environ,
        GIT_AUTHOR_NAME="Louis Maddox",
        GIT_AUTHOR_EMAIL="louismmx@gmail.com",
        GIT_COMMITTER_NAME="Louis Maddox",
        GIT_COMMITTER_EMAIL="louismmx@gmail.com",
    )
    return subprocess.run(
        ["git", "commit-tree", tree, *parents, "-m", msg],
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()


def write_lease(seat: str, old: str | None, fields: dict) -> bool:
    """CAS the lease ref from `old` (None: must not exist) to a new commit carrying `fields`."""
    msg = f"exchange lease {seat}: {fields.get('state')} {fields.get('session', '')}"
    commit = make_commit("lease.toml", fields, old, msg)
    lease = f"--force-with-lease={ref(seat, 'lease')}:{old or ''}"
    return ok("push", "-q", lease, "origin", f"{commit}:{ref(seat, 'lease')}")


def create_ref(name: str, target: str) -> bool:
    """Atomic create: fails if the ref already exists on origin."""
    return ok("push", "-q", f"--force-with-lease={name}:", "origin", f"{target}:{name}")


def live(lease: dict, at: dt.datetime) -> bool:
    return lease.get("state") == "held" and parse_time(lease["expires"]) > at


def short(sha: str) -> str:
    return sha[:12]


ADDRESS = re.compile(r"^(exchange|intervention)\(([^)]*)\)")


def three_way(cfg: dict) -> str:
    """The activation commit of three-way mode, or "" while the exchange is two-way."""
    return cfg["exchange"].get("three_way", "")


def active_seats(cfg: dict) -> list[str]:
    """Seats that can receive and take turns. A seat marked `mode = "three-way"` is active only
    once [exchange].three_way names the activation commit; every other seat is always active."""
    return [
        name
        for name, seat in cfg["seats"].items()
        if seat.get("mode") != "three-way" or three_way(cfg)
    ]


def legacy_pair(cfg: dict) -> set[str]:
    return set(cfg["exchange"].get("both", ["seat-a", "seat-b"]))


def recipients(to: str, cfg: dict, header: bool = True) -> set[str]:
    """The active seats addressed by a `to` value. In an intervention header (header=True) the
    paused chat seats' names `claude` / `chatgpt` mean the legacy pair, as check.py has always
    read them; in a commit subject they address nobody, as the two-seat runner's tags did."""
    active = set(active_seats(cfg))
    out: set[str] = set()
    for token in re.split(r"[,+\s]+", to.strip()):
        if not token:
            continue
        if token in cfg["seats"]:
            out.add(token)
        elif token == "both" or (header and token in ("claude", "chatgpt")):
            out |= legacy_pair(cfg)
        elif token in ("all", "seats", "swarm"):
            out |= active
    return out & active


def seat_start(seat: str, cfg: dict) -> str:
    if cfg["seats"][seat].get("mode") == "three-way":
        return three_way(cfg)
    return cfg["seats"][seat].get("start") or cfg["exchange"]["start"]


def acked(seat: str) -> set[str]:
    """Short shas this seat has acknowledged: explicit acks plus answered wakes."""
    keys = {n.rsplit("/", 1)[1] for n in remote_refs(ref(seat, "ack/"))}
    keys |= {n.rsplit("/", 1)[1] for n in remote_refs(ref(seat, "done/"))}
    return keys


OPEN_Q = re.compile(r"^\*\*Open question:\*\*\s*(.+)$", re.M)
INHERITED = re.compile(r"^\*\*Inherited question:\*\*.*$", re.M)


def turn_seat(path: str, cfg: dict) -> str | None:
    """The seat that wrote a turn file <YYYY-MM-DD-HHMM>-<seat>-<slug>.md, if any."""
    base = path.rsplit("/", 1)[-1]
    for name in cfg["seats"]:
        if re.match(rf"^\d{{4}}-\d{{2}}-\d{{2}}-\d{{4}}-{re.escape(name)}-.+\.md$", base):
            return name
    return None


def peer_turns(seat: str, since: str, cfg: dict) -> list[dict]:
    """Research turns by the other active seats that landed in since..origin/master, newest first."""
    peers = set(active_seats(cfg)) - {seat}
    out = git(
        "log",
        "--format=@%H%x09%s",
        "--name-only",
        "--diff-filter=AM",
        f"{since}..origin/master",
        "--",
        TURN_DIR,
        check=False,
    )
    turns, cur = [], None
    for line in out.splitlines():
        if line.startswith("@"):
            sha, subject = line[1:].split("\t", 1)
            cur = {"sha": sha, "subject": subject}
        elif line.strip() and cur:
            who = turn_seat(line.strip(), cfg)
            if who in peers and line.count("/") == TURN_DIR.count("/"):
                turns.append({**cur, "seat": who, "file": line.strip().rsplit("/", 1)[-1]})
                cur = None
    return turns


def peers_working_on(seat: str, cfg: dict) -> dict:
    out = {}
    at = now_utc()
    for o in seat_names(cfg):
        if o == seat:
            continue
        lease = read_lease(o)[1]
        if lease.get("working_on") and live(lease, at):
            out[o] = lease["working_on"]
    return out


def open_questions(cfg: dict, working: dict) -> list[dict]:
    """Questions declared by turns (`**Open question:**`) that no turn has inherited yet, with any
    seat currently working on them. Key: <turn-file-stem>#<n>."""
    files = [
        f
        for f in git("ls-tree", "--name-only", "origin/master", TURN_DIR, check=False).splitlines()
        if turn_seat(f, cfg)
    ]
    texts = {f: git("show", f"origin/master:{f}", check=False) for f in files}
    inherited = "\n".join(m.group(0) for t in texts.values() for m in INHERITED.finditer(t))
    out = []
    for f in sorted(files):
        stem = f.rsplit("/", 1)[-1][:-3]
        for n, m in enumerate(OPEN_Q.finditer(texts[f]), 1):
            key = f"{stem}#{n}"
            if key in inherited:
                continue
            taken = [o for o, note in working.items() if key in note]
            out.append(
                {
                    "key": key,
                    "from": turn_seat(f, cfg),
                    "question": m.group(1).strip()[:300],
                    "taken_by": taken,
                }
            )
    return out


def pending_interventions(
    seat: str, cfg: dict, acks: set[str], tree: str = "origin/master"
) -> list[dict]:
    """Interventions on origin/master still owed by `seat`.
    Per-seat rule (added at or after the three-way activation, or addressed outside the legacy pair):
    pending until this seat acknowledges the commit that added the file. Legacy rule (earlier,
    within the legacy pair): pending while the status line says `open`, as check.py reports."""
    epoch = three_way(cfg)
    out = []
    listing = git("ls-tree", "--name-only", tree, INTERVENTIONS + "/", check=False)
    for name in sorted(listing.splitlines()):
        base = name.rsplit("/", 1)[-1]
        if not (base.startswith("20") and base.endswith(".md")):
            continue
        text = git("show", f"{tree}:{name}", check=False)
        f = {}
        for line in text.splitlines():
            if not line.strip():
                break
            k, sep, v = line.partition(":")
            if not sep:
                break
            f[k.strip().lower()] = v.strip()
        whom = recipients(f.get("to", ""), cfg)
        if seat not in whom:
            continue
        added = git(
            "log", "--diff-filter=A", "--format=%H", tree, "--", name, check=False
        ).splitlines()
        key = added[-1] if added else ""
        per_seat = bool(epoch) and bool(key) and ok("merge-base", "--is-ancestor", epoch, key)
        per_seat = per_seat or not (whom <= legacy_pair(cfg))
        is_open = f.get("status", "").split()[:1] == ["open"]
        if per_seat:
            owed = short(key) not in acks if key else is_open
        else:
            owed = is_open and short(key) not in acks
        if owed:
            out.append(
                {
                    "file": base,
                    "sha": key,
                    "kind": f.get("kind", "?"),
                    "to": f.get("to", ""),
                    "concerns": f.get("concerns", "?"),
                }
            )
    return out


# --- three-way rounds: the sync barrier --------------------------------------------------------
# Three-way mode always runs in rounds. Round n has a fixed seat set and a pinned start revision,
# recorded once in refs/heads/exchange/rounds/<n> by whichever seat opens it. Each seat completes
# the round exactly once, with one landed turn or an explicit pass, recorded as
# refs/heads/exchange/<seat>/round/<n>. Seats work in parallel and publish whenever ready; the
# barrier gates only the next round: no seat begins round n+1 until every seat in round n has
# completed it. Round n+1 starts from the newest landed turn of round n (round n's start if all
# passed), so every seat, however late it polls, starts from the same revision.
PASS_MSG = "exchange pass"
SKIP_MSG = "exchange skip"


def timeout_settings(cfg: dict) -> dict:
    policy = cfg["exchange"].get("barrier_timeout", {})
    if not policy.get("enabled", False):
        return {}
    for key in ("cold_start_seconds", "repair_seconds", "min_clean_per_seat", "multiplier"):
        if type(policy.get(key)) is not int or policy[key] < 1:
            raise SystemExit(f"barrier_timeout.{key} must be a positive integer")
    if not isinstance(policy.get("profile"), str) or not re.fullmatch(
        r"[A-Za-z0-9_.-]+", policy["profile"]
    ):
        raise SystemExit(
            "barrier_timeout.profile must identify the comparable harness/effort setup"
        )
    return policy


def timeout_budget(policy: dict, seats: list[str], history: list[dict]) -> dict:
    samples = {s: [] for s in seats}
    for row in history:
        if row["profile"] != policy["profile"] or set(row["seats"]) != set(seats):
            continue
        for seat, elapsed in row["samples"].items():
            samples[seat].append((elapsed, row["round"]))
    usable = all(len(v) >= policy["min_clean_per_seat"] for v in samples.values())
    observed = max((max(v) for v in samples.values() if v), default=None)
    return {
        "timeout_seconds": max(1, policy["multiplier"] * observed[0])
        if usable
        else policy["cold_start_seconds"],
        "timeout_source": "observed" if usable else "cold-start",
        "observed_max_seconds": str(observed[0]) if observed else "",
        "sample_rounds": ",".join(map(str, sorted({n for v in samples.values() for _, n in v}))),
        "sample_counts": ",".join(f"{s}:{len(v)}" for s, v in samples.items()),
    }


def ref_toml(refs: dict, name: str, file: str) -> dict:
    sha = refs.get(name)
    if not sha:
        return {}
    if not ok("cat-file", "-e", sha):
        git("fetch", "-q", "origin", name, check=False)
    data = git("show", f"{sha}:{file}", check=False)
    return tomllib.loads(data) if data else {}


def skipped(sha: str) -> bool:
    return git("log", "-1", "--format=%s", sha, check=False).startswith(SKIP_MSG)


def repair_record(refs: dict, seat: str, n: int) -> dict:
    return ref_toml(refs, ref(seat, f"repair/{n}"), "repair.toml")


def ref_snapshot() -> dict[str, str]:
    return remote_refs("refs/heads/exchange/")


def round_record(n: int, refs: dict[str, str]) -> tuple[str | None, dict]:
    sha = refs.get(f"refs/heads/exchange/rounds/{n}")
    if not sha:
        return None, {}
    if not ok("cat-file", "-e", sha):
        git("fetch", "-q", "origin", f"refs/heads/exchange/rounds/{n}")
    return sha, tomllib.loads(git("show", f"{sha}:round.toml"))


def is_pass(sha: str) -> bool:
    return git("log", "-1", "--format=%s", sha, check=False).startswith(PASS_MSG)


def completion(seat: str, n: int, refs: dict[str, str]) -> dict | None:
    """Seat's completion of round n: its round ref pointing at a turn on master, or at a pass. A
    round ref claimed for a publication that has not landed (yet) is not a completion."""
    sha = refs.get(ref(seat, f"round/{n}"))
    if not sha:
        return None
    if not ok("cat-file", "-e", sha):
        git("fetch", "-q", "origin", ref(seat, f"round/{n}"), check=False)
    if is_pass(sha):
        return {"kind": "pass", "sha": sha}
    if skipped(sha):
        return {
            "kind": "skip",
            "sha": sha,
            "handoff": ref_toml(refs, ref(seat, f"round/{n}"), "skip.toml"),
        }
    if ok("merge-base", "--is-ancestor", sha, "origin/master"):
        return {"kind": "turn", "sha": sha}
    return None


def newest(shas: list[str]) -> str | None:
    """The commit that descends from all the others (they are all on master's line)."""
    best = None
    for s in shas:
        if best is None or ok("merge-base", "--is-ancestor", best, s):
            best = s
    return best


def round_state(
    cfg: dict, refs: dict[str, str] | None = None, history: bool = False, timing: bool = False
) -> dict:
    """The current round (the lowest one not completed by every seat in it), its pinned start
    revision and seat set, and who has completed it. With history, the completed rounds too."""
    refs = ref_snapshot() if refs is None else refs
    n, start, seats, past = 1, three_way(cfg), active_seats(cfg), []
    excluded, timings, handoffs = {}, [], {}
    while True:
        rec_sha, rec = round_record(n, refs)
        if rec:
            start, seats = rec["start"], rec["seats"].split(",")
            for seat in seats:
                excluded.pop(seat, None)
        else:
            joined = {
                seat for seat, rnd in excluded.items() if refs.get(ref(seat, f"rejoin/{rnd}"))
            }
            seats = [seat for seat in active_seats(cfg) if seat not in excluded or seat in joined]
        done = {s: completion(s, n, refs) for s in seats}
        if rec and all(done.values()):
            end = newest([d["sha"] for d in done.values() if d["kind"] == "turn"]) or start
            if history:
                past.append(
                    {
                        "round": n,
                        "start": start,
                        "seats": seats,
                        "completed": end,
                        "done": {s: {**d, **commit_info(d["sha"])} for s, d in done.items()},
                    }
                )
            for seat, outcome in done.items():
                if outcome["kind"] == "skip":
                    excluded[seat] = n
                    handoffs[seat] = outcome["handoff"]
            if timing and rec.get("timeout_profile"):
                samples = {}
                for seat, outcome in done.items():
                    if outcome["kind"] != "turn":
                        continue
                    event = ref_toml(refs, ref(seat, f"published/{n}"), "published.toml")
                    recovery = repair_record(refs, seat, n)
                    if (
                        event.get("turn") == outcome["sha"]
                        and event.get("at")
                        and event.get("clean") == "yes"
                        and (not recovery or parse_time(recovery["at"]) > parse_time(event["at"]))
                    ):
                        elapsed = (
                            parse_time(event["at"]) - parse_time(rec["opened_at"])
                        ).total_seconds()
                        if elapsed >= 0:
                            samples[seat] = int(elapsed)
                timings.append(
                    {
                        "round": n,
                        "profile": rec["timeout_profile"],
                        "seats": seats,
                        "samples": samples,
                    }
                )
            n, start = n + 1, end
            continue
        out = {
            "round": n,
            "start": start,
            "seats": seats,
            "record": rec_sha,
            "done": {s: (d["kind"] if d else None) for s, d in done.items()},
            "timeout": {
                k: rec[k]
                for k in (
                    "opened_at",
                    "deadline",
                    "timeout_seconds",
                    "timeout_source",
                    "timeout_profile",
                    "observed_max_seconds",
                    "sample_rounds",
                    "sample_counts",
                )
                if k in rec
            },
            "excluded": excluded,
            "skip_handoffs": handoffs,
            "repairs": {
                seat: repair_record(refs, seat, n)
                for seat in seats
                if ref(seat, f"repair/{n}") in refs
            },
        }
        if timing:
            out["timings"] = timings
        if history:
            out["history"] = past
        return out


def commit_info(sha: str) -> dict:
    """Enough to count reactive turns per resolved question, follow-through and time to resolution."""
    if is_pass(sha) or skipped(sha):
        return {"time": git("log", "-1", "--format=%cI", sha)}
    files = [
        f
        for f in git("show", "--name-only", "--format=", sha).splitlines()
        if f.startswith(TURN_DIR) and f.endswith(".md") and f.count("/") == TURN_DIR.count("/")
    ]
    inherited, opened = [], []
    for f in files:
        text = git("show", f"{sha}:{f}", check=False)
        inherited += [m.group(0) for m in INHERITED.finditer(text)]
        opened += [m.group(1).strip()[:200] for m in OPEN_Q.finditer(text)]
    return {
        "time": git("log", "-1", "--format=%cI", sha),
        "subject": git("log", "-1", "--format=%s", sha),
        "files": files,
        "inherited": inherited,
        "open_questions": opened,
    }


def open_round(cfg: dict, st: dict) -> str:
    """The round record of the current round, creating it (CAS, first opener wins) if needed."""
    if st["record"]:
        return st["record"]
    name = f"refs/heads/exchange/rounds/{st['round']}"
    fields = {"round": st["round"], "start": st["start"], "seats": ",".join(st["seats"])}
    policy = timeout_settings(cfg)
    if policy:
        samples = round_state(cfg, timing=True)["timings"]
        budget = timeout_budget(policy, st["seats"], samples)
        opened = now_utc()
        fields.update(
            budget,
            timeout_profile=policy["profile"],
            opened_at=iso(opened),
            deadline=iso(opened + dt.timedelta(seconds=budget["timeout_seconds"])),
            repair_seconds=policy["repair_seconds"],
        )
    rec = make_commit(
        "round.toml", fields, None, f"exchange round {st['round']}: start {short(st['start'])}"
    )
    if create_ref(name, rec):
        return rec
    return remote_sha(name)


def blockers(st: dict, cfg: dict) -> list[str]:
    """What the round is waiting for, seat by seat: never resolved silently, only by the seat
    completing or the owner stopping or restarting the exchange."""
    at, out = now_utc(), []
    for s in st["seats"]:
        if st["done"].get(s):
            continue
        lease = read_lease(s)[1]
        if lease.get("state") == "held" and lease.get("round") == str(st["round"]):
            if live(lease, at):
                state = f"working (lease until {lease['expires']}" + (
                    f"; on: {lease['working_on']})" if lease.get("working_on") else ")"
                )
            else:
                state = f"lease expired at {lease['expires']} without completing; the owner restarts or stops it"
        elif lease.get("state") == "held" and live(lease, at):
            state = "holds a lease outside the rounds (two-seat runner?); the owner stops it"
        elif lease.get("state") == "released" and lease.get("round") == str(st["round"]):
            state = "released its lease without completing; it has not started again"
        else:
            state = "has not started this round"
        out.append(f"{s}: {state}")
    return out


def cutover_conflicts(seat: str, cfg: dict) -> list[str]:
    """Live leases taken without a round: a seat still on the two-seat runner. Three-way rounds
    start only after a clean handoff (README: Three-way mode, cutover)."""
    at = now_utc()
    return [
        o
        for o in seat_names(cfg)
        if o != seat and live(read_lease(o)[1], at) and not read_lease(o)[1].get("round")
    ]


def claim_ref(name: str, head: str) -> str:
    """Point `name` at the publication `head`: created if absent; moved if it still names an
    unlanded draft (a publication that failed and is being retried); 'landed' if it names a turn
    already on master or a pass (the round or wake is complete: a duplicate)."""
    cur = remote_sha(name)
    if cur is None:
        return "ok" if create_ref(name, head) else "lost"
    if cur == head:
        return "ok"
    if not ok("cat-file", "-e", cur):
        git("fetch", "-q", "origin", name, check=False)
    if ok("merge-base", "--is-ancestor", cur, "origin/master") or is_pass(cur) or skipped(cur):
        return "landed"
    return (
        "ok"
        if ok("push", "-q", f"--force-with-lease={name}:{cur}", "origin", f"{head}:{name}")
        else "lost"
    )


def resolve(wake: str) -> str:
    sha = git("rev-parse", "--verify", f"{wake}^{{commit}}", check=False)
    if not SHA.match(sha):
        raise SystemExit(f"unknown wake commit {wake!r}; fetch first")
    return sha


def stamp() -> str:
    return now_utc().strftime("%Y%m%dT%H%M%SZ")


# ---------------------------------------------------------------------------------------------
def inbox(seat: str) -> dict:
    """Everything still owed by `seat`, newest first; read-only. Each seat has its own cursor
    (in its lease) and its own acknowledgements, so a broadcast stays pending for every intended
    seat until that seat acknowledges it."""
    cfg = config()
    fetch()
    _, lease = read_lease(seat)
    cursor = lease.get("cursor") or seat_start(seat, cfg)
    master = git("rev-parse", "origin/master")
    acks = acked(seat)
    pending = [n.rsplit("/", 1)[1] for n in remote_refs(ref(seat, "pending/"))]
    others = [s for s in seat_names(cfg) if s != seat]
    log = git("log", "--format=%H%x09%s", f"{cursor}..origin/master") if cursor != master else ""
    own = set(remote_refs(ref(seat, "done/")).values())  # this seat's own publications
    addressed, receipts = [], []
    watch = tuple(cfg["exchange"].get("watch", []))
    for line in log.splitlines():
        sha, subject = line.split("\t", 1)
        if sha in own or short(sha) in acks:
            continue
        m = ADDRESS.match(subject)
        if m:
            if seat in recipients(m.group(2), cfg, header=False):
                addressed.append({"sha": sha, "subject": subject})
        elif watch and not subject.startswith("journal:"):
            files = git("show", "--name-only", "--format=", sha).splitlines()
            if any(f.startswith(watch) for f in files):
                receipts.append({"sha": sha, "subject": subject})
    interventions = pending_interventions(seat, cfg, acks)
    waiting = [w for w in pending if w not in acks]
    box = {
        "seat": seat,
        "others": others,
        "cursor": cursor,
        "master": master,
        "addressed": addressed,
        "receipts": receipts,
        "pending": waiting,
        "interventions": interventions,
        "lease": {k: lease.get(k) for k in ("state", "session", "wake", "expires", "working_on")},
        "other_working_on": {o: read_lease(o)[1].get("working_on") for o in others},
    }
    if three_way(cfg):
        # the shared peer sync: what landed, what is open, who is on what. None of it is owed.
        working = peers_working_on(seat, cfg)
        box["peer_turns"] = peer_turns(seat, cursor, cfg)
        box["peers_working_on"] = working
        box["open_questions"] = open_questions(cfg, working)
        st = round_state(cfg)
        box["round"] = {
            **st,
            "may_begin": seat in st["seats"] and not st["done"].get(seat),
            "waiting_on": [s for s in st["seats"] if not st["done"].get(s)],
        }
    return box


def begin(seat: str, wake: str | None, session: str, note: str | None = None) -> int:
    fetch()
    cfg = config()
    if seat not in active_seats(cfg):
        print(f"INACTIVE: {seat} takes part only in three-way mode, which the owner enables")
        return 2
    rnd = None
    if three_way(cfg):
        clash = cutover_conflicts(seat, cfg)
        if clash:
            print(
                f"CUTOVER: {', '.join(clash)} holds a live lease taken outside the rounds (the two-seat "
                "runner). Three-way rounds start only after a clean handoff; the owner stops that session."
            )
            return 9
        st = round_state(cfg)
        if seat not in st["seats"]:
            print(
                f"NOT IN ROUND {st['round']}: its seat set is {st['seats']}; the owner decides any change"
            )
            return 2
        if st["done"].get(seat):
            print(
                f"BARRIER: {seat} has completed round {st['round']} ({st['done'][seat]}); the next round "
                "opens when every seat has completed this one. Waiting on:"
            )
            print("\n".join("  " + b for b in blockers(st, cfg)))
            return 8
        rec = open_round(cfg, st)
        snapshot = ref_snapshot()
        _, chosen = round_record(st["round"], snapshot)
        if (
            not rec
            or not chosen
            or seat not in chosen["seats"].split(",")
            or completion(seat, st["round"], snapshot)
        ):
            print("BARRIER: the round changed before begin; refresh the inbox")
            return 8
        rnd = {"round": str(st["round"]), "base": chosen["start"]}
        wake = wake or rec  # a round turn nothing addressed: its wake is the round itself
    if not wake:
        print("--wake is required")
        return 2
    wake = resolve(wake)
    if short(wake) in acked(seat) and not remote_sha(ref(seat, f"done/{short(wake)}")):
        create_ref(ref(seat, f"dup/{short(wake)}-{stamp()}"), wake)
        print(f"DUPLICATE {short(wake)}: already acknowledged by {seat}; nothing to do")
        return 3
    if remote_sha(ref(seat, f"done/{short(wake)}")):
        create_ref(ref(seat, f"dup/{short(wake)}-{stamp()}"), wake)
        print(
            f"DUPLICATE {short(wake)}: already answered by "
            f"{remote_sha(ref(seat, 'done/' + short(wake)))}; nothing to do"
        )
        return 3
    old, lease = read_lease(seat)
    at = now_utc()
    if live(lease, at) and lease.get("session") != session:
        create_ref(ref(seat, f"pending/{short(wake)}"), wake)
        print(
            f"BUSY: session {lease['session']} holds {seat} until {lease['expires']} "
            f"(wake {lease.get('wake')}); recorded pending/{short(wake)}"
        )
        return 4
    fields = {
        "state": "held",
        "seat": seat,
        "session": session,
        "wake": wake,
        "acquired": iso(at),
        "expires": iso(at + LEASE_TTL),
        "cursor": lease.get("cursor") or seat_start(seat, config()),
        "base": git("rev-parse", "origin/master"),
    }
    if rnd:
        fields.update(rnd)  # the pinned start of this seat's round, the same for every seat
    if note:
        fields["working_on"] = note.replace('"', "'").replace("\n", " ")[:300]
    if not write_lease(seat, old, fields):
        print("BUSY: lost the lease race; another session took it")
        return 4
    print(
        f"BEGIN {seat} wake {short(wake)} session {session} lease until {fields['expires']}"
        + (f" round {rnd['round']} from {short(rnd['base'])}" if rnd else "")
    )
    print(json.dumps(inbox(seat), indent=1))
    return 0


def renew(seat: str, session: str, note: str | None = None) -> int:
    """Extend the lease; optionally record what the seat is working on (visible to the other
    seat through its inbox, and waking nobody). Prints anything addressed to this seat that
    landed since the turn began, so a seat working on can check its premise."""
    old, lease = read_lease(seat)
    if lease.get("session") != session or lease.get("state") != "held":
        print("LOST: the lease is not ours")
        return 5
    lease["expires"] = iso(now_utc() + LEASE_TTL)
    if note is not None:
        lease["working_on"] = note.replace('"', "'").replace("\n", " ")[:300]
    if not write_lease(seat, old, lease):
        print("LOST: the lease changed underneath")
        return 5
    box = inbox(seat)
    arrived = box["addressed"] + box["interventions"]
    print(f"RENEWED until {lease['expires']}")
    if arrived:
        print("ARRIVED since this turn began (read before continuing):")
        print(json.dumps(arrived, indent=1))
    if three_way(config()) and lease.get("base"):
        landed = peer_turns(seat, lease["base"], config())
        if landed:
            print("PEER TURNS since this turn began (check whether they change your premise):")
            print(json.dumps(landed, indent=1))
    return 0


def owner_allows(enabled: str, expires: str, at: dt.datetime) -> tuple[bool, str]:
    if enabled != "true":
        return False, "seat disabled (owner pause)"
    if at >= parse_time(expires):
        return False, f"expired at {expires}"
    return True, "ok"


def guard(
    seat: str,
    session: str,
    enabled: str,
    expires: str,
    now: str | None,
    acking: tuple[str, ...] = (),
) -> tuple[bool, str]:
    at = parse_time(now) if now else now_utc()
    allowed, why = owner_allows(enabled, expires, at)
    if not allowed:
        return False, why
    _, lease = read_lease(seat)
    if lease.get("session") != session or not live(lease, at):
        return False, "seat lease not held by this session"
    # read the turn being published (HEAD), so a legacy status flipped in this commit counts
    owed = pending_interventions(
        seat, config(), acked(seat) | {short(k) for k in acking}, tree="HEAD"
    )
    if owed:
        lines = "\n".join(f"{i['file']}\t{i['kind']}\t{i['concerns']}" for i in owed)
        return False, (
            "interventions owed by this seat and not acknowledged by this publication "
            "(answer them and pass --ack <sha>, or flip a legacy status):\n" + lines
        )
    return True, "ok"


TURN_DIR = "docs/journal/2026-12-08-exchange/"


def answers_inherited(seat: str, base: str = "origin/master") -> tuple[bool, str]:
    """The turn being published must add this seat's turn file, and that file must name the
    question it inherited and either point to where it is answered or say what is still missing."""
    added = git(
        "diff", "--name-only", "--diff-filter=A", f"{base}...HEAD", "--", TURN_DIR
    ).splitlines()
    turns = [f for f in added if re.search(rf"/[^/]*-{re.escape(seat)}-[^/]*\.md$", f)]
    if not turns:
        return (
            False,
            f"no new turn file {TURN_DIR}<YYYY-MM-DD-HHMM>-{seat}-<slug>.md in this commit",
        )
    for f in turns:
        text = (ROOT / f).read_text(encoding="utf-8")
        if "**Inherited question:**" not in text:
            return False, f"{f} does not state its **Inherited question:**"
        if "**Answer:**" not in text and "**Still open:**" not in text:
            return False, f"{f} neither points to its **Answer:** nor says what is **Still open:**"
    return True, "ok"


def write_acks(seat: str, keys: list[str]) -> list[str]:
    """Create exchange/<seat>/ack/<sha12> for each key (idempotent: an existing ack stays)."""
    made = []
    for k in keys:
        sha = resolve(k)
        name = ref(seat, f"ack/{short(sha)}")
        if remote_sha(name) or create_ref(name, sha):
            made.append(short(sha))
    return made


def ack(seat: str, session: str, keys: list[str]) -> int:
    fetch()
    _, lease = read_lease(seat)
    if lease.get("session") != session or not live(lease, now_utc()):
        print("LOST: acknowledgements need this seat's live lease")
        return 5
    print("ACKED " + " ".join(write_acks(seat, keys)))
    return 0


def peer_sync(seat: str, seen: str | None, cfg: dict) -> tuple[bool, str]:
    """Three-way publication check: `seen` must name the newest peer turn on origin/master, so no
    peer result lands unread between the seat's last look and its publication. It never waits for a
    peer (the round barrier gates beginning the next round, not publishing in this one); it only
    refuses to publish past a peer turn that has not been read."""
    if not three_way(cfg):
        return True, "two-way"
    since = seen if seen else three_way(cfg)  # turns from before three-way mode are context
    if seen and not ok("merge-base", "--is-ancestor", resolve(seen), "origin/master"):
        return False, f"--seen {seen} is not on origin/master"
    newer = peer_turns(seat, since, cfg)
    if seen:
        newer = [t for t in newer if t["sha"] != resolve(seen)]
    if newer:
        lines = "\n".join(f"{t['sha'][:12]} {t['seat']} {t['file']}" for t in newer)
        return False, (
            "peer turns landed that this publication has not read; read them, decide whether "
            f"they change the answer, then publish with --seen {newer[0]['sha'][:12]}:\n" + lines
        )
    return True, "ok"


def publish(
    seat: str,
    session: str,
    wake: str,
    enabled: str,
    expires: str,
    now: str | None,
    acks: tuple[str, ...] = (),
    seen: str | None = None,
) -> int:
    fetch()
    wake = resolve(wake)
    if not ok("merge-base", "--is-ancestor", "origin/master", "HEAD") and not ok(
        "rebase", "-q", "origin/master"
    ):
        subprocess.run(["git", "rebase", "--abort"], cwd=ROOT, capture_output=True)
        print("REBASE CONFLICT: resolve, recommit and publish again")
        return 6
    head = git("rev-parse", "HEAD")
    acks = tuple(resolve(k) for k in acks)
    cfg = config()
    tw = bool(three_way(cfg))
    rnd = None
    if tw:
        rnd = read_lease(seat)[1].get("round")
        st = round_state(cfg)
        if rnd != str(st["round"]) or st["done"].get(seat):
            print(
                f"BARRIER: {seat} has no open turn in round {st['round']} (lease round {rnd}, "
                f"completed: {st['done'].get(seat)}); one turn or pass per seat per round"
            )
            return 8
    timed = tw and bool(st["timeout"].get("deadline"))
    good, why = guard(seat, session, enabled, expires, now, acks)
    if good:
        synced, why7 = peer_sync(seat, seen, config())
        if not synced:
            print(f"UNREAD PEER RESULT: {why7}")
            return 7
    if good:
        good, why = answers_inherited(seat)
    if not good:
        create_ref(ref(seat, f"blocked/{short(wake)}-{stamp()}"), head)
        print(f"BLOCKED: {why}\nLocal work kept at {head} under exchange/{seat}/blocked/")
        return 5
    for attempt in range(4):
        if ok("merge-base", "--is-ancestor", "origin/master", "HEAD") or ok(
            "rebase", "-q", "origin/master"
        ):
            head = git("rev-parse", "HEAD")
            done = ref(seat, f"done/{short(wake)}")
            if tw:
                # re-check after every rebase: a peer turn that landed since the last check is read
                # before this publication goes out, never pushed past
                synced, why7 = peer_sync(seat, seen, cfg)
                if not synced:
                    create_ref(ref(seat, f"blocked/{short(wake)}-{stamp()}"), head)
                    print(
                        f"UNREAD PEER RESULT (landed during publication): {why7}\nDraft kept at {head} "
                        f"(rebased; also under exchange/{seat}/blocked/). Nothing was acknowledged."
                    )
                    return 7
                if timed:
                    # The outcome, timing record, wake and master update form one transaction.
                    # Never reserve an unlanded outcome that a later skip might overwrite.
                    good, why = guard(seat, session, enabled, expires, now, acks)
                    if not good:
                        create_ref(ref(seat, f"blocked/{short(wake)}-{stamp()}"), head)
                        print(f"BLOCKED: {why}; draft preserved at {head}")
                        return 5
                    outcome = ref(seat, f"round/{rnd}")
                    clock = ref(seat, f"published/{rnd}")
                    if remote_sha(outcome) or remote_sha(done):
                        kept = create_ref(ref(seat, f"blocked/{short(wake)}-{stamp()}"), head)
                        print(
                            f"BARRIER: round {rnd} or wake already has an outcome; "
                            f"draft {'preserved on origin' if kept else 'kept locally'} at {head}"
                        )
                        return 8
                    clean = (
                        "no"
                        if blocked_draft(seat, int(rnd), st["timeout"]["opened_at"], ref_snapshot())
                        else "yes"
                    )
                    event = make_commit(
                        "published.toml",
                        {"at": iso(now_utc()), "turn": head, "clean": clean},
                        None,
                        f"exchange publication time {seat} round {rnd}",
                    )
                    if ok(
                        "push",
                        "-q",
                        "--atomic",
                        f"--force-with-lease={outcome}:",
                        f"--force-with-lease={done}:",
                        f"--force-with-lease={clock}:",
                        "origin",
                        "HEAD:master",
                        f"{head}:{outcome}",
                        f"{head}:{done}",
                        f"{event}:{clock}",
                    ):
                        git("fetch", "-q", "origin", "master")
                        print(f"LANDED {head} (round {rnd})")
                        if acks:
                            print("ACKED " + " ".join(write_acks(seat, list(acks))))
                        return 0
                    fetch()
                    if remote_sha(outcome) == head and ok(
                        "merge-base", "--is-ancestor", head, "origin/master"
                    ):
                        # A disconnected client can lose the success response after origin committed.
                        if acks:
                            print("ACKED " + " ".join(write_acks(seat, list(acks))))
                        print(f"LANDED {head} (round {rnd})")
                        return 0
                    continue
                # one publication per (seat, wake) and one completion per (seat, round); a claim on an
                # unlanded draft from a failed attempt moves with the retry
                for name in (done, ref(seat, f"round/{rnd}")):
                    got = claim_ref(name, head)
                    if got != "ok":
                        print(
                            f"DUPLICATE: {name.removeprefix('refs/heads/')} is "
                            f"{'already complete' if got == 'landed' else 'held by another publication'}; not pushing"
                        )
                        return 3
                if ok("push", "-q", "origin", "HEAD:master"):
                    git("fetch", "-q", "origin", "master")
                    if ok("merge-base", "--is-ancestor", head, "origin/master"):
                        print(f"LANDED {head} (round {rnd})")
                        if acks:
                            print("ACKED " + " ".join(write_acks(seat, list(acks))))
                        return 0
                git("fetch", "-q", "origin", "master")
                continue
            # the dedupe gate: one publication per (seat, wake), ever
            if remote_sha(done) and remote_sha(done) != head:
                print(f"DUPLICATE {short(wake)} at publication; not pushing")
                return 3
            if not remote_sha(done) and not create_ref(done, head):
                print(f"DUPLICATE {short(wake)}: another publication won")
                return 3
            if ok("push", "-q", "origin", "HEAD:master"):
                git("fetch", "-q", "origin", "master")
                if ok("merge-base", "--is-ancestor", head, "origin/master"):
                    print(f"LANDED {head}")
                    if acks:
                        print("ACKED " + " ".join(write_acks(seat, list(acks))))
                    return 0
            # move the done marker with the rebased head before retrying
            git("fetch", "-q", "origin", "master")
            if ok("rebase", "-q", "origin/master"):
                new = git("rev-parse", "HEAD")
                ok("push", "-q", f"--force-with-lease={done}:{head}", "origin", f"{new}:{done}")
        else:
            subprocess.run(["git", "rebase", "--abort"], cwd=ROOT, capture_output=True)
            print("REBASE CONFLICT: resolve, recommit and publish again")
            return 6
    print("PUSH FAILED after retries")
    return 6


def pass_round(
    seat: str, session: str, note: str | None, enabled: str, expires: str, now: str | None
) -> int:
    """Complete this seat's round with nothing to publish: no journal commit, no acknowledgement,
    no reply. Recorded as exchange/<seat>/round/<n> pointing at a pass commit outside master."""
    fetch()
    cfg = config()
    if not three_way(cfg):
        print("pass exists only in three-way rounds")
        return 2
    at = parse_time(now) if now else now_utc()
    allowed, why = owner_allows(enabled, expires, at)
    if not allowed:
        print(f"BLOCKED: {why}")
        return 5
    _, lease = read_lease(seat)
    if lease.get("session") != session or not live(lease, at):
        print("LOST: a pass needs this seat's live lease")
        return 5
    st = round_state(cfg)
    rnd = lease.get("round")
    if rnd != str(st["round"]) or st["done"].get(seat):
        print(f"BARRIER: no open turn in round {st['round']} for {seat}")
        return 8
    obj = make_commit(
        "pass.toml",
        {
            "seat": seat,
            "round": rnd,
            "session": session,
            "note": (note or "").replace('"', "'")[:200],
        },
        st["start"],
        f"{PASS_MSG} {seat} round {rnd}",
    )
    # Creating the pass object can take time. Check the owner cutoff again
    # immediately before exposing the round completion to other seats.
    allowed, why = owner_allows(enabled, expires, parse_time(now) if now else now_utc())
    if not allowed:
        print(f"BLOCKED: {why}")
        return 5
    outcome = ref(seat, f"round/{rnd}")
    got = (
        ("ok" if create_ref(outcome, obj) else "lost") if st["timeout"] else claim_ref(outcome, obj)
    )
    if got != "ok":
        print(f"DUPLICATE: round {rnd} already complete for {seat}")
        return 3
    print(f"PASSED round {rnd}")
    return 0


def blocked_draft(seat: str, n: int, opened_at: str, refs: dict[str, str]) -> str:
    lease_ref = refs.get(ref(seat, "lease"))
    if not lease_ref:
        return ""
    lease = ref_toml(refs, ref(seat, "lease"), "lease.toml")
    if lease.get("round") != str(n) or not lease.get("wake"):
        return ""
    first = parse_time(opened_at).strftime("%Y%m%dT%H%M%SZ")
    prefix = ref(seat, f"blocked/{short(lease['wake'])}-")
    drafts = [
        (key, sha)
        for key, sha in refs.items()
        if key.startswith(prefix) and key.removeprefix(prefix) >= first
    ]
    return max(drafts)[1] if drafts else ""


def recover_round(
    action: str,
    seat: str,
    rnd: int,
    enabled: str,
    expires: str,
    now: str | None,
    note: str | None,
    seen: str | None,
) -> int:
    """Custodian actions taking explicit owner window inputs, never changing another seat's holds."""
    fetch()
    cfg = config()
    policy = timeout_settings(cfg)
    at = parse_time(now) if now else now_utc()
    allowed, why = owner_allows(enabled, expires, at)
    if not allowed or not three_way(cfg) or not policy:
        print(f"BLOCKED: {why if not allowed else 'timed barrier is not enabled'}")
        return 5
    refs = ref_snapshot()
    st = round_state(cfg, refs)
    if action == "rejoin":
        if st["excluded"].get(seat) != rnd:
            print(f"BARRIER: {seat} has no outstanding skip from round {rnd}")
            return 8
        if not seen or resolve(seen) != git("rev-parse", "origin/master"):
            print("BLOCKED: catch up with master and give its exact SHA with --seen")
            return 5
        if live(read_lease(seat)[1], at):
            print("BLOCKED: the previous turn lease is still live; depart or let it expire")
            return 5
        name = ref(seat, f"rejoin/{rnd}")
        target = make_commit(
            "rejoin.toml",
            {"seat": seat, "skipped_round": rnd, "seen": resolve(seen)},
            None,
            f"exchange rejoin {seat} after round {rnd}",
        )
    else:
        rec_sha, record = round_record(rnd, refs)
        if (
            rnd != st["round"]
            or seat not in st["seats"]
            or st["done"].get(seat)
            or not record.get("deadline")
        ):
            print(f"BARRIER: no open timed turn in round {rnd} for {seat}")
            return 8
        draft = blocked_draft(seat, rnd, record["opened_at"], refs)
        recovery = st["repairs"].get(seat)
        if action == "repair":
            if recovery:
                print(f"REPAIR ALREADY RECORDED for {seat} round {rnd} until {recovery['until']}")
                return 3
            if at < parse_time(record["deadline"]) and not draft:
                print(f"NOT DUE: no recorded block; deadline is {record['deadline']}")
                return 8
            until = min(
                parse_time(expires), at + dt.timedelta(seconds=int(record["repair_seconds"]))
            )
            name = ref(seat, f"repair/{rnd}")
            target = make_commit(
                "repair.toml",
                {
                    "seat": seat,
                    "round": rnd,
                    "round_ref": rec_sha,
                    "at": iso(at),
                    "until": iso(until),
                    "draft": draft,
                    "reason": "publication-blocked" if draft else "timeout",
                },
                None,
                f"exchange repair {seat} round {rnd}",
            )
        else:
            others = [s for s in st["seats"] if s != seat]
            if len(others) < 2 or not all(st["done"].get(s) in ("turn", "pass") for s in others):
                print("BARRIER: a skip requires two or more other seats that have completed")
                return 8
            if (
                not recovery
                or recovery["round_ref"] != rec_sha
                or at < parse_time(recovery["until"])
            ):
                print("BARRIER: the recorded repair window must finish before a skip")
                return 8
            clean_note = (
                " ".join((note or "").split()).replace('"', "'").replace(chr(92), "/")[:800]
            )
            if not clean_note:
                print("BLOCKED: give a repair handoff or the unanswered question with --note")
                return 5
            name = ref(seat, f"round/{rnd}")
            target = make_commit(
                "skip.toml",
                {
                    "seat": seat,
                    "round": rnd,
                    "round_ref": rec_sha,
                    "at": iso(at),
                    "repair": refs[ref(seat, f"repair/{rnd}")],
                    "draft": draft or recovery["draft"],
                    "note": clean_note,
                },
                None,
                f"{SKIP_MSG} {seat} round {rnd}",
            )
    allowed, why = owner_allows(enabled, expires, parse_time(now) if now else now_utc())
    if not allowed:
        print(f"BLOCKED: {why}")
        return 5
    if not create_ref(name, target):
        print(f"DUPLICATE: {name} already resolved or concurrent write won; refresh")
        return 3
    print(f"{action.upper()} {seat} round {rnd} {target}")
    return 0


def recovery_due(st: dict, refs: dict[str, str], at: dt.datetime) -> tuple[str, str] | None:
    deadline = st["timeout"].get("deadline")
    if not deadline:
        return None
    for seat, done in st["done"].items():
        if done:
            continue
        recovery = st["repairs"].get(seat)
        if recovery:
            others = [d for s, d in st["done"].items() if s != seat]
            if (
                len(others) >= 2
                and all(d in ("turn", "pass") for d in others)
                and at >= parse_time(recovery["until"])
            ):
                return "SKIP_READY", seat
        elif at >= parse_time(deadline) or blocked_draft(
            seat, st["round"], st["timeout"]["opened_at"], refs
        ):
            return "REPAIR_DUE", seat
    return None


def rounds(as_json: bool) -> int:
    cfg = config()
    fetch()
    if not three_way(cfg):
        print("two-way: no rounds")
        return 0
    refs = ref_snapshot()
    st = round_state(cfg, refs, history=True, timing=True)
    st["waiting_on"] = blockers(st, cfg)
    st["recovery_due"] = recovery_due(st, refs, now_utc()) if timeout_settings(cfg) else None
    print(json.dumps(st, indent=1))
    return 0


def end(seat: str, session: str) -> int:
    fetch()
    old, lease = read_lease(seat)
    if lease.get("session") != session:
        print("not our lease; nothing to release")
        return 0
    # The cursor moves only to where this turn began, and not even that far while an addressed
    # commit at or before that point is still unacknowledged by this seat: anything owed stays
    # visible (this seat's own publication is excluded by its done ref).
    base = lease.get("base") or lease.get("cursor")
    owed = inbox(seat)["addressed"]
    if base and any(ok("merge-base", "--is-ancestor", a["sha"], base) for a in owed):
        base = lease.get("cursor") or seat_start(seat, config())
    lease.update(state="released", released=iso(now_utc()), cursor=base)
    if not write_lease(seat, old, lease):
        print("lease changed underneath; not released")
        return 5
    box = inbox(seat)
    more = box["addressed"] or box["pending"] or box["interventions"]
    print(json.dumps(box, indent=1))
    print("MORE: wake this seat again" if more else "IDLE: nothing waiting")
    return 0


def wait(seat: str, interval: int, timeout: int, expires: str | None) -> int:
    """Block until `seat` has something to do and its lease is free. Polls origin with git only,
    once per `interval` seconds: no model is involved while waiting. Two-way: WORK when something
    is owed (an addressed commit, a pending wake, an intervention). Three-way: wait_round, which
    returns only when a round opens for this seat.
    Exit 0 with the inbox printed, 10 on timeout (run it again), 11 at expiry."""
    cfg = config()
    start = now_utc()
    last = None
    if three_way(cfg):
        return wait_round(seat, interval, timeout, expires, cfg)
    while True:
        at = now_utc()
        if expires and at >= parse_time(expires):
            print("EXPIRED")
            return 11
        head = git("ls-remote", "origin", "refs/heads/master", check=False).split("\t")[0]
        pend = remote_refs(ref(seat, "pending/"))
        key = (head, tuple(sorted(pend)))
        if key != last:
            last = key
            box = inbox(seat)
            _, lease = read_lease(seat)
            busy = live(lease, now_utc())
            if (box["addressed"] or box["pending"] or box["interventions"]) and not busy:
                print("WORK")
                print(json.dumps(box, indent=1))
                return 0
        if (now_utc() - start).total_seconds() >= timeout:
            print("TIMEOUT: nothing yet; run wait again")
            return 10
        import time

        time.sleep(interval)


def wait_round(seat: str, interval: int, timeout: int, expires: str | None, cfg: dict) -> int:
    """Three-way: block at the barrier. Returns ROUND (exit 0) once this seat has an open turn in the
    current round and its lease is free: that is the only wake, so addressed commits, interventions
    and open questions that arrive meanwhile queue for the next round instead of bypassing it.
    Peer turns of the current round can be read at any time; they wake nobody."""
    import time

    start, last = now_utc(), None
    policy = timeout_settings(cfg)
    while True:
        if expires and now_utc() >= parse_time(expires):
            print("EXPIRED")
            return 11
        snap = (
            git("ls-remote", "origin", "refs/heads/master", check=False).split("\t")[0],
            tuple(sorted(ref_snapshot().items())),
        )
        if snap != last:
            last = snap
            fetch()
            refs = ref_snapshot()
            st = round_state(cfg, refs)
            busy = live(read_lease(seat)[1], now_utc())
            if (
                policy
                and not busy
                and not st["repairs"].get(seat)
                and st["timeout"].get("deadline")
                and (
                    seat in st["seats"]
                    and not st["done"].get(seat)
                    and (
                        now_utc() >= parse_time(st["timeout"]["deadline"])
                        or blocked_draft(seat, st["round"], st["timeout"]["opened_at"], refs)
                    )
                )
            ):
                print(f"REPAIR_DUE {seat} round {st['round']}; check the owner window and custody")
                return 12
            if (
                seat in st["seats"]
                and not st["done"].get(seat)
                and not busy
                and not st["repairs"].get(seat)
            ):
                print(
                    f"ROUND {st['round']} from {st['start']}: read the journal at that revision, then begin"
                )
                print(json.dumps(inbox(seat), indent=1))
                return 0
        if st["done"].get(seat) and policy:
            due = recovery_due(st, refs, now_utc())
            if due:
                action, target = due
                print(f"{action} {target} round {st['round']}; check the owner window and custody")
                return 12
        if (now_utc() - start).total_seconds() >= timeout:
            st = round_state(cfg)
            print(f"TIMEOUT at the barrier of round {st['round']}; run wait again. Waiting on:")
            print("\n".join("  " + b for b in blockers(st, cfg)))
            return 10
        time.sleep(interval)


def show() -> int:
    cfg = config()
    fetch()
    print(json.dumps(cfg, indent=1, default=str))
    for seat in seat_names(cfg):
        print(seat, json.dumps(read_lease(seat)[1]))
        for name, sha in sorted(remote_refs(f"refs/heads/exchange/{seat}/").items()):
            print("  ", name.removeprefix("refs/heads/"), sha[:12])
    return 0


def main() -> int:
    p = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    p.add_argument(
        "command",
        choices=[
            "inbox",
            "begin",
            "renew",
            "guard",
            "publish",
            "end",
            "show",
            "wait",
            "ack",
            "pass",
            "round",
            "repair",
            "skip",
            "rejoin",
        ],
    )
    p.add_argument("--round-number", type=int, help="exact round for repair, skip, or rejoin")
    p.add_argument(
        "--seen", help="publish (three-way): the newest peer turn this publication has read"
    )
    p.add_argument(
        "--ack",
        nargs="*",
        default=[],
        help="publish/ack: addressed commits or intervention "
        "commits this turn answers (acknowledged for this seat only)",
    )
    p.add_argument("--interval", type=int, default=60)
    p.add_argument("--timeout", type=int, default=540)
    p.add_argument("--seat")
    p.add_argument("--session")
    p.add_argument("--wake")
    p.add_argument("--enabled", choices=["true", "false"])
    p.add_argument("--expires")
    p.add_argument("--now", help="override the clock (tests only)")
    p.add_argument("--json", action="store_true")
    p.add_argument(
        "--note",
        help="begin/renew: one line saying what this seat is taking on (name an "
        "open-question key to take it)",
    )
    a = p.parse_args()
    if a.command == "show":
        return show()
    if a.command == "round":
        return rounds(a.json)
    if a.seat not in config()["seats"]:
        p.error(f"--seat must be one of {seat_names(config())}")
    if a.command == "wait":
        return wait(a.seat, a.interval, a.timeout, a.expires)
    if a.command == "inbox":
        print(json.dumps(inbox(a.seat), indent=1))
        return 0
    if a.command in ("repair", "skip", "rejoin"):
        if not (a.enabled and a.expires and a.round_number and a.round_number > 0):
            p.error("--enabled, --expires, and a positive --round-number are required")
        return recover_round(
            a.command, a.seat, a.round_number, a.enabled, a.expires, a.now, a.note, a.seen
        )
    if not a.session:
        p.error("--session is required")
    if a.command == "begin":
        return begin(a.seat, a.wake, a.session, a.note)
    if a.command == "renew":
        return renew(a.seat, a.session, a.note)
    if a.command == "end":
        return end(a.seat, a.session)
    if a.command == "ack":
        return ack(a.seat, a.session, a.ack)
    if not (a.enabled and a.expires):
        p.error("--enabled and --expires are required")
    if a.command == "pass":
        return pass_round(a.seat, a.session, a.note, a.enabled, a.expires, a.now)
    if a.command == "guard":
        good, why = guard(
            a.seat, a.session, a.enabled, a.expires, a.now, tuple(resolve(k) for k in a.ack)
        )
        print("OK" if good else f"BLOCKED: {why}")
        return 0 if good else 5
    return publish(a.seat, a.session, a.wake, a.enabled, a.expires, a.now, tuple(a.ack), a.seen)


if __name__ == "__main__":
    sys.exit(main())
