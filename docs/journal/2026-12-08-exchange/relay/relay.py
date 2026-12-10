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
  relay.py begin   --seat A --wake SHA --session ID
  relay.py renew   --seat A --session ID [--note "what this seat is working on"]
  relay.py guard   --seat A --session ID --enabled true|false --expires ISO [--now ISO]
  relay.py publish --seat A --session ID --wake SHA --enabled true|false --expires ISO
  relay.py end     --seat A --session ID
  relay.py wait    --seat A [--interval 60] [--timeout 540] [--expires ISO]   # git-only poll
  relay.py show
Exit codes: 0 ok; 3 duplicate (wake already answered); 4 busy (another live session of the seat);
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
    git("fetch", "-q", "origin", "+refs/heads/exchange/*:refs/remotes/origin/exchange/*", check=False)


def read_lease(seat: str) -> tuple[str | None, dict]:
    sha = remote_sha(ref(seat, "lease"))
    if not sha:
        return None, {}
    git("fetch", "-q", "origin", ref(seat, "lease"))
    text = git("show", f"{sha}:lease.toml", check=False)
    return sha, (tomllib.loads(text) if text else {})


def write_lease(seat: str, old: str | None, fields: dict) -> bool:
    """CAS the lease ref from `old` (None: must not exist) to a new commit carrying `fields`."""
    body = "".join(f'{k} = "{v}"\n' for k, v in fields.items())
    blob = git("hash-object", "-w", "--stdin", inp=body)
    tree = git("mktree", inp=f"100644 blob {blob}\tlease.toml\n")
    parents = ["-p", old] if old else []
    env = dict(os.environ, GIT_AUTHOR_NAME="Louis Maddox", GIT_AUTHOR_EMAIL="louismmx@gmail.com",
               GIT_COMMITTER_NAME="Louis Maddox", GIT_COMMITTER_EMAIL="louismmx@gmail.com")
    msg = f"exchange lease {seat}: {fields.get('state')} {fields.get('session', '')}"
    commit = subprocess.run(["git", "commit-tree", tree, *parents, "-m", msg], cwd=ROOT, env=env,
                            capture_output=True, text=True, check=True).stdout.strip()
    lease = f"--force-with-lease={ref(seat, 'lease')}:{old or ''}"
    return ok("push", "-q", lease, "origin", f"{commit}:{ref(seat, 'lease')}")


def create_ref(name: str, target: str) -> bool:
    """Atomic create: fails if the ref already exists on origin."""
    return ok("push", "-q", f"--force-with-lease={name}:", "origin", f"{target}:{name}")


def live(lease: dict, at: dt.datetime) -> bool:
    return lease.get("state") == "held" and parse_time(lease["expires"]) > at


def short(sha: str) -> str:
    return sha[:12]


def resolve(wake: str) -> str:
    sha = git("rev-parse", "--verify", f"{wake}^{{commit}}", check=False)
    if not SHA.match(sha):
        raise SystemExit(f"unknown wake commit {wake!r}; fetch first")
    return sha


def stamp() -> str:
    return now_utc().strftime("%Y%m%dT%H%M%SZ")


# ---------------------------------------------------------------------------------------------
def inbox(seat: str) -> dict:
    """Everything that should wake `seat`, newest first; read-only."""
    cfg = config()
    fetch()
    _, lease = read_lease(seat)
    cursor = lease.get("cursor") or cfg["exchange"]["start"]
    master = git("rev-parse", "origin/master")
    done = {n.rsplit("/", 1)[1] for n in remote_refs(ref(seat, "done/"))}
    pending = [n.rsplit("/", 1)[1] for n in remote_refs(ref(seat, "pending/"))]
    others = [s for s in seat_names(cfg) if s != seat]
    tags = (f"exchange({seat})", "exchange(both)", f"intervention({seat})", "intervention(both)",
            "intervention(swarm)")
    log = git("log", "--format=%H%x09%s", f"{cursor}..origin/master") if cursor != master else ""
    own = set(remote_refs(ref(seat, "done/")).values())  # this seat's own publications
    addressed, receipts = [], []
    watch = tuple(cfg["exchange"].get("watch", []))
    for line in log.splitlines():
        sha, subject = line.split("\t", 1)
        if sha in own:
            continue
        if subject.startswith(tags):
            addressed.append({"sha": sha, "subject": subject})
        elif watch and not subject.startswith(("exchange(", "journal:")):
            files = git("show", "--name-only", "--format=", sha).splitlines()
            if any(f.startswith(watch) for f in files):
                receipts.append({"sha": sha, "subject": subject})
    opened = subprocess.run([sys.executable, str(CHECK), seat], cwd=ROOT, capture_output=True,
                            text=True)
    interventions = [l for l in opened.stdout.splitlines() if l and not l.startswith("no open")]
    waiting = [w for w in pending if w not in done]
    return {"seat": seat, "others": others, "cursor": cursor, "master": master,
            "addressed": [a for a in addressed if short(a["sha"]) not in done],
            "receipts": [r for r in receipts if short(r["sha"]) not in done],
            "pending": waiting, "interventions": interventions,
            "lease": {k: lease.get(k) for k in ("state", "session", "wake", "expires", "working_on")},
            "other_working_on": {o: read_lease(o)[1].get("working_on") for o in others}}


def begin(seat: str, wake: str, session: str) -> int:
    fetch()
    wake = resolve(wake)
    if remote_sha(ref(seat, f"done/{short(wake)}")):
        create_ref(ref(seat, f"dup/{short(wake)}-{stamp()}"), wake)
        print(f"DUPLICATE {short(wake)}: already answered by "
              f"{remote_sha(ref(seat, 'done/' + short(wake)))}; nothing to do")
        return 3
    old, lease = read_lease(seat)
    at = now_utc()
    if live(lease, at) and lease.get("session") != session:
        create_ref(ref(seat, f"pending/{short(wake)}"), wake)
        print(f"BUSY: session {lease['session']} holds {seat} until {lease['expires']} "
              f"(wake {lease.get('wake')}); recorded pending/{short(wake)}")
        return 4
    fields = {"state": "held", "seat": seat, "session": session, "wake": wake,
              "acquired": iso(at), "expires": iso(at + LEASE_TTL),
              "cursor": lease.get("cursor") or config()["exchange"]["start"],
              "base": git("rev-parse", "origin/master")}
    if not write_lease(seat, old, fields):
        print("BUSY: lost the lease race; another session took it")
        return 4
    print(f"BEGIN {seat} wake {short(wake)} session {session} lease until {fields['expires']}")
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
    return 0


def guard(seat: str, session: str, enabled: str, expires: str, now: str | None) -> tuple[bool, str]:
    at = parse_time(now) if now else now_utc()
    if enabled != "true":
        return False, "scheduled task disabled (owner pause)"
    if at >= parse_time(expires):
        return False, f"expired at {expires}"
    _, lease = read_lease(seat)
    if lease.get("session") != session or not live(lease, at):
        return False, "seat lease not held by this session"
    r = subprocess.run([sys.executable, str(CHECK), seat], cwd=ROOT, capture_output=True,
                       text=True)
    if r.returncode:
        return False, "open interventions not yet answered:\n" + r.stdout
    return True, "ok"


TURN_DIR = "docs/journal/2026-12-08-exchange/"


def answers_inherited(seat: str, base: str = "origin/master") -> tuple[bool, str]:
    """The turn being published must add this seat's turn file, and that file must name the
    question it inherited and either point to where it is answered or say what is still missing."""
    added = git("diff", "--name-only", "--diff-filter=A", f"{base}...HEAD", "--", TURN_DIR).splitlines()
    turns = [f for f in added if re.search(rf"/[^/]*-{re.escape(seat)}-[^/]*\.md$", f)]
    if not turns:
        return False, f"no new turn file {TURN_DIR}<YYYY-MM-DD-HHMM>-{seat}-<slug>.md in this commit"
    for f in turns:
        text = (ROOT / f).read_text(encoding="utf-8")
        if "**Inherited question:**" not in text:
            return False, f"{f} does not state its **Inherited question:**"
        if "**Answer:**" not in text and "**Still open:**" not in text:
            return False, f"{f} neither points to its **Answer:** nor says what is **Still open:**"
    return True, "ok"


def publish(seat: str, session: str, wake: str, enabled: str, expires: str, now: str | None) -> int:
    fetch()
    wake = resolve(wake)
    head = git("rev-parse", "HEAD")
    good, why = guard(seat, session, enabled, expires, now)
    if good:
        good, why = answers_inherited(seat)
    if not good:
        create_ref(ref(seat, f"blocked/{short(wake)}-{stamp()}"), head)
        print(f"BLOCKED: {why}\nLocal work kept at {head} under exchange/{seat}/blocked/")
        return 5
    for attempt in range(4):
        if ok("merge-base", "--is-ancestor", "origin/master", "HEAD") or \
                ok("rebase", "-q", "origin/master"):
            head = git("rev-parse", "HEAD")
            # the dedupe gate: one publication per (seat, wake), ever
            done = ref(seat, f"done/{short(wake)}")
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


def end(seat: str, session: str) -> int:
    fetch()
    old, lease = read_lease(seat)
    if lease.get("session") != session:
        print("not our lease; nothing to release")
        return 0
    # the cursor moves only to where this turn began: anything that landed during the turn is
    # still ahead of it and shows in the inbox below (this seat's own publication is excluded)
    lease.update(state="released", released=iso(now_utc()), cursor=lease.get("base") or lease.get("cursor"))
    if not write_lease(seat, old, lease):
        print("lease changed underneath; not released")
        return 5
    box = inbox(seat)
    more = box["addressed"] or box["pending"] or box["interventions"]
    print(json.dumps(box, indent=1))
    print("MORE: wake this seat again" if more else "IDLE: nothing waiting")
    return 0


def wait(seat: str, interval: int, timeout: int, expires: str | None) -> int:
    """Block until something is waiting for `seat` and its seat lease is free (or ours to take).
    Polls origin with git only, once per `interval` seconds: no model is involved while waiting.
    Exit 0 when there is work (prints the inbox), 10 on timeout (run it again), 11 at expiry."""
    start = now_utc()
    last = None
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
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("command", choices=["inbox", "begin", "renew", "guard", "publish", "end", "show", "wait"])
    p.add_argument("--interval", type=int, default=60)
    p.add_argument("--timeout", type=int, default=540)
    p.add_argument("--seat")
    p.add_argument("--session")
    p.add_argument("--wake")
    p.add_argument("--enabled", choices=["true", "false"])
    p.add_argument("--expires")
    p.add_argument("--now", help="override the clock (tests only)")
    p.add_argument("--json", action="store_true")
    p.add_argument("--note", help="renew: one line saying what this seat is working on")
    a = p.parse_args()
    if a.command == "show":
        return show()
    if a.seat not in config()["seats"]:
        p.error(f"--seat must be one of {seat_names(config())}")
    if a.command == "wait":
        return wait(a.seat, a.interval, a.timeout, a.expires)
    if a.command == "inbox":
        print(json.dumps(inbox(a.seat), indent=1))
        return 0
    if not a.session:
        p.error("--session is required")
    if a.command == "begin":
        return begin(a.seat, a.wake, a.session)
    if a.command == "renew":
        return renew(a.seat, a.session, a.note)
    if a.command == "end":
        return end(a.seat, a.session)
    if not (a.enabled and a.expires):
        p.error("--enabled and --expires are required")
    if a.command == "guard":
        good, why = guard(a.seat, a.session, a.enabled, a.expires, a.now)
        print("OK" if good else f"BLOCKED: {why}")
        return 0 if good else 5
    return publish(a.seat, a.session, a.wake, a.enabled, a.expires, a.now)


if __name__ == "__main__":
    sys.exit(main())
