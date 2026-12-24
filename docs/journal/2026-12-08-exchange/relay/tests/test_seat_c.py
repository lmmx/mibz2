#!/usr/bin/env python3
"""Local fixture for three-way mode, which always runs in rounds with a sync barrier: everyone
works in parallel and publishes once per round when ready; nobody begins the next round until every
seat has completed this one, and all start it from the same revision. Also: the shared peer sync
(peer turns, open questions, announced work, --seen including a peer landing mid-push), routing,
per-seat acknowledgement, duplicates, retries, restart from refs, passes, expiry and pause without
release, the cutover refusal, C off by default, and A/B compatibility against the two-seat runner.

Nothing here touches GitHub. Each run builds, in a temporary directory:
  origin.git   a bare repository standing in for lmmx/mibz2 (relay files and a small journal)
  new/, b/, c/ working clones with this branch's relay.py and check.py (one per seat, as each
               agent would have its own checkout)
  old/         a working clone with the two-seat relay.py and check.py from --old-rev (default
               origin/master of the repository this file lives in), for the compatibility check

Usage: python3 test_seat_c.py [--old-rev REV] [--keep]
Exit 0 when every check passes; each check prints PASS or FAIL.
"""

from __future__ import annotations

import argparse
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
RELAY = HERE.parent
REPO = RELAY.parents[3]
EX = "docs/journal/2026-12-08-exchange"
ENV = dict(
    os.environ,
    GIT_AUTHOR_NAME="Louis Maddox",
    GIT_AUTHOR_EMAIL="louismmx@gmail.com",
    GIT_COMMITTER_NAME="Louis Maddox",
    GIT_COMMITTER_EMAIL="louismmx@gmail.com",
)
FAILS: list[str] = []


def sh(cwd, *args, check=True, inp=None):
    r = subprocess.run(args, cwd=cwd, env=ENV, input=inp, capture_output=True, text=True)
    if check and r.returncode:
        raise SystemExit(f"{' '.join(map(str, args))} failed in {cwd}:\n{r.stdout}\n{r.stderr}")
    return r


def git(cwd, *args, check=True):
    return sh(cwd, "git", *args, check=check).stdout.strip()


def relay(cwd, *args, before_push=None):
    command = [sys.executable, f"{EX}/relay/relay.py", *args]
    if before_push:
        fixture = """
import subprocess, sys
from pathlib import Path
sys.path.insert(0, str(Path(sys.argv[1]).parent))
import relay
original_ok = relay.ok
def race(*args):
    global hook
    if hook and args == ("push", "-q", "origin", "HEAD:master"):
        cmd, hook = hook, None
        subprocess.run(cmd, shell=True, check=True, capture_output=True)
    return original_ok(*args)
_, script, hook, *args = sys.argv
sys.argv = [script, *args]
relay.ok = race
raise SystemExit(relay.main())
"""
        command = [sys.executable, "-c", fixture, command[1], before_push, *args]
    r = subprocess.run(command, cwd=cwd, env=ENV, capture_output=True, text=True)
    return r.returncode, r.stdout + r.stderr


def pub(cwd, seat, session, wake, acks=(), seen="auto", enabled="true", before_push=None):
    """publish; wake None = the round record of this seat's lease; seen "auto" = newest peer turn."""
    if wake is None:
        wake = lease(cwd, seat).get("wake")
    if seen == "auto":
        pt = inbox(cwd, seat).get("peer_turns") or []
        seen = pt[0]["sha"] if pt else None
    args = [
        "publish",
        "--seat",
        seat,
        "--session",
        session,
        "--wake",
        wake,
        "--enabled",
        enabled,
        "--expires",
        "2099-01-01T00:00:00Z",
    ]
    if acks:
        args += ["--ack", *acks]
    if seen:
        args += ["--seen", seen]
    return relay(cwd, *args, before_push=before_push)


def landed(out):
    return out.split("LANDED ")[1].split()[0] if "LANDED " in out else ""


def lease(cwd, seat):
    return json.loads(
        sh(
            cwd,
            sys.executable,
            "-c",
            f"import sys,json; sys.path.insert(0,'{EX}/relay'); import relay; print(json.dumps(relay.read_lease('{seat}')[1]))",
        ).stdout
    )


def expire_lease(cwd, seat):
    """Stand-in for a session that vanished: its lease runs out without `end`."""
    sh(
        cwd,
        sys.executable,
        "-c",
        f"import sys; sys.path.insert(0,'{EX}/relay'); import relay; "
        f"old, l = relay.read_lease('{seat}'); l['expires'] = '2000-01-01T00:00:00Z'; "
        f"assert relay.write_lease('{seat}', old, l)",
    )


def remote(cwd, name):
    out = git(cwd, "ls-remote", "origin", name)
    return out.split("\t")[0] if out else ""


def remote_list(cwd, prefix):
    return sorted(git(cwd, "ls-remote", "origin", prefix + "*").splitlines())


def inbox(cwd, seat):
    code, out = relay(cwd, "inbox", "--seat", seat)
    assert code == 0, out
    return json.loads(out)


def check(name, cond, detail=""):
    print(("PASS " if cond else "FAIL ") + name + ("" if cond else f"\n     {detail}"))
    if not cond:
        FAILS.append(name)


def commit(cwd, subject, files=None):
    for path, text in (files or {}).items():
        p = cwd / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    git(cwd, "add", "-A")
    git(cwd, "commit", "-q", "--allow-empty", "-m", subject)
    git(cwd, "push", "-q", "origin", "HEAD:master")
    return git(cwd, "rev-parse", "HEAD")


def sync(cwd):
    git(cwd, "fetch", "-q", "origin")
    git(cwd, "checkout", "-q", "-B", "master", "origin/master")


def intervention(to, status="open", kind="question"):
    return (
        f"kind: {kind}\nauthor: fixture\narrived: fixture\nto: {to}\nconcerns: fixture\n"
        f"status: {status}\n\nbody\n"
    )


def turn(seat, n):
    return {
        f"{EX}/2026-12-11-00{n:02d}-{seat}-t{n}.md": f"# turn {n}\n\n**Inherited question:** q{n}\n**Answer:** §1\n"
    }


def set_three_way(cwd, sha):
    p = cwd / EX / "relay/relay.toml"
    p.write_text(p.read_text().replace('three_way = ""', f'three_way = "{sha}"'))


def write_turn(cwd, seat, n, inherited, open_q=None):
    body = f"# turn {n}\n\n**Inherited question:** {inherited}\n**Answer:** §1\n"
    if open_q:
        body += f"\n**Open question:** {open_q}\n"
    path = cwd / f"{EX}/2026-12-11-01{n:02d}-{seat}-t{n}.md"
    path.write_text(body)
    return path.name[:-3]


def build(tmp: pathlib.Path, old_rev: str):
    origin = tmp / "origin.git"
    seed = tmp / "seed"
    git(tmp, "init", "-q", "--bare", "-b", "master", str(origin))
    git(tmp, "init", "-q", "-b", "master", str(seed))
    for rel in ("relay/relay.py", "relay/relay.toml", "interventions/check.py"):
        dst = seed / EX / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(RELAY.parent / rel, dst)
    (seed / EX / "README.md").write_text("# exchange index\n\n## Autonomous continuation\n")
    (seed / EX / "interventions" / "README.md").write_text("protocol\n")
    git(seed, "remote", "add", "origin", str(origin))
    git(seed, "add", "-A")
    git(seed, "commit", "-q", "-m", "journal: fixture seed")
    start = git(seed, "rev-parse", "HEAD")
    s = (seed / EX / "relay/relay.toml").read_text()
    import re

    s = re.sub(r'^start = "[0-9a-f]+"', f'start = "{start}"', s, count=1, flags=re.M)
    s = re.sub(r'^three_way = ".*"$', 'three_way = ""', s, count=1, flags=re.M)
    (seed / EX / "relay/relay.toml").write_text(s)
    git(seed, "commit", "-qam", "journal: fixture config")
    git(seed, "push", "-q", "origin", "HEAD:master")
    clones = {}
    for name in ("a", "b", "c", "old"):
        d = tmp / name
        git(tmp, "clone", "-q", str(origin), str(d))
        clones[name] = d
    # the two-seat runner, for the compatibility check (uncommitted, in its own clone)
    for rel in ("relay/relay.py", "interventions/check.py"):
        text = git(REPO, "show", f"{old_rev}:{EX}/{rel}")
        (clones["old"] / EX / rel).write_text(text + ("\n" if not text.endswith("\n") else ""))
    return origin, clones, start


def compat(clones):
    """Legacy A/B traffic: the two-seat and three-seat runners agree on what each of A and B owes."""
    a, b, old = clones["a"], clones["b"], clones["old"]
    sync(a)
    x1 = commit(a, "exchange(seat-b): legacy turn for b [wake 000000000000]")
    x2 = commit(a, "exchange(both): legacy broadcast")
    x3 = commit(
        a,
        "intervention(both): legacy note",
        {f"{EX}/interventions/2026-12-11-0001-dot-x.md": intervention("both")},
    )
    x4 = commit(
        a,
        "intervention(both): answered note",
        {
            f"{EX}/interventions/2026-12-11-0002-dot-y.md": intervention(
                "both", "answered somewhere"
            )
        },
    )
    x5 = commit(a, "exchange(seat-a): legacy turn for a [wake 000000000000]")
    x6 = commit(
        a,
        "intervention(claude): legacy claude note",
        {f"{EX}/interventions/2026-12-11-0003-dot-z.md": intervention("claude")},
    )
    for d in (b, old):
        sync(d)
    old_files = {
        "relay/relay.py": (old / EX / "relay/relay.py").read_text(),
        "interventions/check.py": (old / EX / "interventions/check.py").read_text(),
    }
    for seat in ("seat-a", "seat-b"):
        new = inbox(a, seat)
        # the old runner's checkout carries its own uncommitted two-seat files
        legacy = inbox(old, seat)
        same_addr = {x["sha"] for x in new["addressed"]} == {x["sha"] for x in legacy["addressed"]}
        new_iv = sorted(i["file"] for i in new["interventions"])
        old_iv = sorted(l.split("\t")[0] for l in legacy["interventions"])
        check(
            f"compat {seat}: addressed commits identical to the two-seat runner",
            same_addr,
            f"new {new['addressed']}\nold {legacy['addressed']}",
        )
        check(
            f"compat {seat}: open interventions identical to the two-seat runner",
            new_iv == old_iv,
            f"new {new_iv} old {old_iv}",
        )
    git(old, "checkout", "-q", "--", ".")
    return x1, x2, x3, x4, x5, x6, old_files


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--old-rev", default="origin/master")
    ap.add_argument("--keep", action="store_true")
    args = ap.parse_args()
    tmp = pathlib.Path(tempfile.mkdtemp(prefix="relay-seat-c-"))
    try:
        origin, cl, start = build(tmp, args.old_rev)
        a, b, c = cl["a"], cl["b"], cl["c"]

        # --- A/B compatibility before seat-c is active --------------------------------------
        x1, x2, x3, x4, x5, x6, old_files = compat(cl)
        old = cl["old"]
        sync(c)
        code, out = relay(c, "begin", "--seat", "seat-c", "--wake", x2, "--session", "c0")
        check("inactive seat-c: begin refused (exit 2)", code == 2, out)
        check(
            "inactive seat-c: inbox owes nothing",
            not any(inbox(c, "seat-c")[k] for k in ("addressed", "interventions")),
        )

        # --- two-way mode: the new runner adds no three-way fields or checks ------------------
        sync(a)
        boxa = inbox(a, "seat-a")
        check(
            "two-way mode: inbox has no peer-sync fields",
            not any(k in boxa for k in ("peer_turns", "open_questions", "peers_working_on")),
        )

        # --- two-way mode: no rounds, no barrier (a seat may begin again at once) --------------
        sync(a)
        code, out = relay(a, "begin", "--seat", "seat-a", "--wake", x5, "--session", "a0")
        write_turn(a, "seat-a", 1, "two-way q")
        git(a, "add", "-A")
        git(
            a,
            "commit",
            "-q",
            "-m",
            "exchange(seat-b): an ordinary two-way turn [wake %s]" % x5[:12],
        )
        code, out = pub(a, "seat-a", "a0", x5, acks=(x3, x6), seen=None)
        tw_turn = landed(out)
        check(
            "two-way: publish needs no --seen and lands as before",
            code == 0 and tw_turn,
            out[-300:],
        )
        relay(a, "end", "--seat", "seat-a", "--session", "a0")
        code, out = relay(a, "begin", "--seat", "seat-a", "--wake", x2, "--session", "a0b")
        check(
            "two-way: the same seat may begin again at once (no barrier), lease has no round",
            code == 0
            and "round" not in out.splitlines()[0]
            and lease(a, "seat-a").get("round") is None,
            out[:300],
        )
        relay(a, "end", "--seat", "seat-a", "--session", "a0b")
        code, out = relay(a, "round")
        check("two-way: no rounds", "two-way" in out, out)

        # --- enable three-way mode at a commit already on master (clean handoff) ----------
        act = git(a, "rev-parse", "HEAD")
        set_three_way(a, act)
        activation = commit(a, "journal: enable three-way mode")
        for d in (b, c):
            sync(d)
        boxc = inbox(c, "seat-c")
        check(
            "history before activation is context only: seat-c owes no legacy commit or note",
            not boxc["addressed"] and not boxc["interventions"],
            json.dumps(boxc)[:400],
        )

        # --- cutover: a session still on the two-seat runner blocks round starts ------------
        sync(old)
        for rel, text in old_files.items():
            (old / EX / rel).write_text(text)
        code, out = relay(old, "begin", "--seat", "seat-b", "--wake", x2, "--session", "old1")
        check("fixture: the two-seat runner takes seat-b's lease (no round)", code == 0, out[-300:])
        code, out = relay(c, "begin", "--seat", "seat-c", "--session", "c0")
        check(
            "cutover: no round starts while a two-seat-runner lease is live (exit 9)",
            code == 9 and "CUTOVER" in out and "seat-b" in out,
            out[-300:],
        )
        relay(old, "end", "--seat", "seat-b", "--session", "old1")
        git(old, "checkout", "-q", "--", ".")

        # --- routing -------------------------------------------------------------------------
        r_c = commit(b, "exchange(seat-c): to c only [wake 000000000000]")
        r_all = commit(b, "exchange(all): to every seat [wake 000000000000]")
        r_ac = commit(b, "exchange(seat-a,seat-c): to a and c [wake 000000000000]")
        r_both = commit(b, "exchange(both): to the legacy pair [wake 000000000000]")
        i_all = commit(
            b,
            "intervention(all): broadcast note",
            {f"{EX}/interventions/2026-12-11-0100-dot-all.md": intervention("all")},
        )
        i_c = commit(
            b,
            "intervention(seat-c): note for c",
            {f"{EX}/interventions/2026-12-11-0101-dot-c.md": intervention("seat-c")},
        )
        for d in (a, c):
            sync(d)
        got = {
            s: {x["sha"] for x in inbox(d, s)["addressed"]}
            for s, d in (("seat-a", a), ("seat-b", b), ("seat-c", c))
        }
        # intervention commits are addressed by their subject too, as in the two-seat runner
        want = {
            "seat-a": {r_all, r_ac, r_both, i_all},
            "seat-b": {r_all, r_both, i_all},
            "seat-c": {r_c, r_all, r_ac, i_all, i_c},
        }
        legacy = {x1, x2, x3, x4, x5, x6} | {tw_turn}  # A/B items from two-way
        for s in want:
            extra = got[s] - want[s] - (legacy if s != "seat-c" else set())
            check(
                f"routing {s}: receives exactly its addressed commits",
                want[s] <= got[s] and not extra,
                f"got {sorted(got[s])} want {sorted(want[s])}",
            )
        ivs = {
            s: sorted(i["file"] for i in inbox(d, s)["interventions"])
            for s, d in (("seat-a", a), ("seat-b", b), ("seat-c", c))
        }
        check(
            "routing interventions: `all` reaches a, b and c; `seat-c` only c; legacy `both` not c",
            "2026-12-11-0100-dot-all.md" in ivs["seat-a"]
            and "2026-12-11-0100-dot-all.md" in ivs["seat-b"]
            and ivs["seat-c"] == ["2026-12-11-0100-dot-all.md", "2026-12-11-0101-dot-c.md"]
            and "2026-12-11-0101-dot-c.md" not in ivs["seat-a"] + ivs["seat-b"],
            json.dumps(ivs),
        )

        # === round 1: B, then C, then A. Everyone works in parallel and publishes when ready ===
        for d in (a, b, c):
            sync(d)
        code, out = relay(b, "begin", "--seat", "seat-b", "--session", "b1")
        check(
            "round 1 opens at the activation commit; B begins without being addressed",
            code == 0 and f"round 1 from {act[:12]}" in out,
            out[:300],
        )
        code, out = relay(a, "begin", "--seat", "seat-a", "--wake", r_both, "--session", "a1")
        check("A begins round 1 in parallel (no speaking order)", code == 0, out[:300])
        # B answers A and leaves a question open for anyone
        bstem = write_turn(
            b, "seat-b", 20, "q-from-a", open_q="does the code tape survive expansion?"
        )
        git(b, "add", "-A")
        git(b, "commit", "-q", "-m", "exchange(seat-a): B to A, with an open question")
        code, out = pub(b, "seat-b", "b1", None, acks=(i_all, x3, x6, r_both))
        b_turn = landed(out)
        check("B publishes first in round 1", code == 0 and b_turn, out[-400:])
        relay(b, "end", "--seat", "seat-b", "--session", "b1")
        key1 = f"{bstem}#1"
        # C starts after B's turn landed and picks up B's question, which nobody addressed to C
        sync(c)
        boxc = inbox(c, "seat-c")
        check(
            "C's inbox: B's turn is visible but not owed by C",
            b_turn in {t["sha"] for t in boxc["peer_turns"]}
            and b_turn not in {x["sha"] for x in boxc["addressed"]},
        )
        check(
            "C sees B's open question as unanswered and untaken",
            any(q["key"] == key1 and not q["taken_by"] for q in boxc["open_questions"]),
            json.dumps(boxc["open_questions"]),
        )
        code, out = relay(
            c,
            "begin",
            "--seat",
            "seat-c",
            "--session",
            "c1",
            "--note",
            f"taking {key1}: price expansion",
        )
        check(
            "C begins round 1, announcing the question it takes",
            code == 0 and "round 1" in out,
            out[:300],
        )
        code, out = relay(c, "begin", "--seat", "seat-c", "--wake", r_c, "--session", "c1x")
        check(
            "a second seat-c session is busy (exit 4) and records pending",
            code == 4 and "pending" in out,
            out,
        )
        sync(a)
        boxa = inbox(a, "seat-a")
        check(
            "A sees what C is pursuing, and the question as taken",
            "seat-c" in boxa["peers_working_on"]
            and any(
                q["key"] == key1 and q["taken_by"] == ["seat-c"] for q in boxa["open_questions"]
            ),
            json.dumps([boxa["peers_working_on"], boxa["open_questions"]]),
        )
        cstem = write_turn(
            c,
            "seat-c",
            21,
            f"({key1}) does the code tape survive expansion?",
            open_q="does the expanded tape stay at par under four lanes?",
        )
        git(c, "add", "-A")
        git(c, "commit", "-q", "-m", "exchange(open): C prices code-tape expansion")
        code, out = pub(c, "seat-c", "c1", None, seen=None)
        check(
            "C's publication blocked while its notes are unacknowledged (exit 5)",
            code == 5 and "2026-12-11-0101-dot-c.md" in out,
            out[-300:],
        )
        code, out = pub(c, "seat-c", "c1", None, acks=(i_all, i_c), seen=None)
        check(
            "three-way publish without --seen refused while B's turn is unread (exit 7)",
            code == 7 and "UNREAD PEER RESULT" in out,
            out[-300:],
        )
        code, out = pub(c, "seat-c", "c1", None, acks=(i_all, i_c), seen=b_turn)
        c_turn = landed(out)
        check(
            "C publishes second, addressed to nobody (`exchange(open)`)",
            code == 0 and c_turn,
            out[-400:],
        )
        code, out = pub(c, "seat-c", "c1", None, acks=(i_all, i_c), seen=c_turn)
        check("a second publication in the same round is refused", code in (3, 8), out[-300:])
        relay(c, "end", "--seat", "seat-c", "--session", "c1")
        key2 = f"{cstem}#1"

        # --- the barrier: C and B have published; neither starts round 2 before A finishes ----
        sync(b)
        i_c2 = commit(
            b,
            "intervention(seat-c): targeted note after C published",
            {f"{EX}/interventions/2026-12-11-0102-dot-c2.md": intervention("seat-c")},
        )
        for d in (a, b, c):
            sync(d)
        code, out = relay(b, "begin", "--seat", "seat-b", "--session", "b2")
        check(
            "barrier: B cannot begin round 2 before A completes (exit 8)",
            code == 8 and "seat-a: working" in out,
            out[-300:],
        )
        code, out = relay(c, "begin", "--seat", "seat-c", "--wake", i_c2, "--session", "c2")
        check("barrier: a targeted wake for C cannot bypass it (exit 8)", code == 8, out[-300:])
        code, out = relay(
            c, "begin", "--seat", "seat-c", "--session", "c2", "--note", f"taking {key2}"
        )
        check("barrier: an open question cannot bypass it either (exit 8)", code == 8, out[-300:])
        code, out = relay(c, "wait", "--seat", "seat-c", "--interval", "1", "--timeout", "3")
        check(
            "C's wait holds at the barrier and names what it waits on (exit 10)",
            code == 10 and "seat-a" in out,
            out[-300:],
        )
        boxb = inbox(b, "seat-b")
        check(
            "B can read updates meanwhile: may_begin false, waiting on A",
            boxb["round"]["may_begin"] is False and boxb["round"]["waiting_on"] == ["seat-a"],
            json.dumps(boxb["round"]),
        )
        waiter = subprocess.Popen(
            [
                sys.executable,
                f"{EX}/relay/relay.py",
                "wait",
                "--seat",
                "seat-c",
                "--interval",
                "1",
                "--timeout",
                "120",
            ],
            cwd=c,
            env=ENV,
            stdout=subprocess.PIPE,
            stderr=subprocess.STDOUT,
            text=True,
        )
        # A has been working all along; it reads both peers before publishing, then continues C
        write_turn(
            a, "seat-a", 22, f"({key2}) does the expanded tape stay at par under four lanes?"
        )
        git(a, "add", "-A")
        git(a, "commit", "-q", "-m", "exchange(seat-c): A continues C's tape result")
        code, out = pub(a, "seat-a", "a1", r_both, acks=(b_turn, i_all), seen=b_turn)
        check(
            "A's stale --seen is refused: C's newer turn is unread (exit 7)",
            code == 7 and c_turn[:12] in out,
            out[-400:],
        )
        code, out = pub(a, "seat-a", "a1", r_both, acks=(b_turn, i_all), seen=c_turn)
        a_turn = landed(out)
        check(
            "A publishes last in round 1, continuing C's result", code == 0 and a_turn, out[-400:]
        )
        relay(a, "end", "--seat", "seat-a", "--session", "a1")
        wout, _ = waiter.communicate(timeout=180)
        check(
            "C's ordinary wait returns ROUND 2 as soon as A completes round 1",
            waiter.returncode == 0 and wout.startswith(f"ROUND 2 from {a_turn}"),
            wout[:300],
        )
        # a late poller: other commits land before B and A look; the pinned start does not move
        sync(b)
        commit(b, "journal: unrelated note after the round closed", {f"{EX}/notes/x.md": "x\n"})
        starts = {}
        for s, d in (("seat-a", a), ("seat-b", b), ("seat-c", c)):
            sync(d)
            starts[s] = json.loads(relay(d, "round")[1])["start"]
        check(
            "every seat, polling early or late, gets the same completed-round revision (A's turn)",
            set(starts.values()) == {a_turn},
            json.dumps(starts),
        )
        boxc = inbox(c, "seat-c")
        owed_c = {x["sha"] for x in boxc["addressed"]}
        check(
            "A's reply to C arrived after C published; it is still pending for C in round 2",
            a_turn in owed_c and i_c2 in owed_c,
            json.dumps(boxc["addressed"])[:400],
        )
        check(
            "B's question answered, C's question answered: neither is open any more",
            not any(q["key"] in (key1, key2) for q in boxc["open_questions"]),
        )

        # === round 2: C, then A (lands while B is publishing), then B =====================
        code, out = relay(c, "begin", "--seat", "seat-c", "--wake", a_turn, "--session", "c2")
        check(
            "C begins round 2 from the pinned revision",
            code == 0 and lease(c, "seat-c").get("base") == a_turn,
            out[:300],
        )
        write_turn(c, "seat-c", 23, "q-from-a")
        git(c, "add", "-A")
        git(c, "commit", "-q", "-m", "exchange(seat-b): C answers A")
        code, out = pub(c, "seat-c", "c2", a_turn, acks=(a_turn, i_c2), seen=a_turn)
        c2 = landed(out)
        check("C publishes first in round 2, acknowledging A's reply", code == 0 and c2, out[-300:])
        relay(c, "end", "--seat", "seat-c", "--session", "c2")
        boxc = inbox(c, "seat-c")
        check(
            "older unhandled wakes are not skipped: C still owes r_c, r_all and r_ac",
            {r_c, r_all, r_ac} <= {x["sha"] for x in boxc["addressed"]},
            json.dumps(boxc["addressed"])[:300],
        )
        sync(a)
        sync(b)
        relay(a, "begin", "--seat", "seat-a", "--session", "a2")
        relay(b, "begin", "--seat", "seat-b", "--session", "b2")
        write_turn(a, "seat-a", 24, "q-a2")
        git(a, "add", "-A")
        git(a, "commit", "-q", "-m", "exchange(open): A round 2")
        write_turn(b, "seat-b", 25, "q-b2")
        git(b, "add", "-A")
        git(b, "commit", "-q", "-m", "exchange(seat-c): B round 2")
        before_b = git(b, "rev-parse", "HEAD")
        hook = (
            f"cd {a} && {sys.executable} {EX}/relay/relay.py publish --seat seat-a --session a2 "
            f"--wake {json.loads(relay(a, 'round')[1])['record']} --enabled true "
            f"--expires 2099-01-01T00:00:00Z --seen {c2}"
        )
        code, out = pub(b, "seat-b", "b2", None, acks=(c_turn,), seen=c2, before_push=hook)
        sync(a)
        relay(a, "end", "--seat", "seat-a", "--session", "a2")
        a2 = git(a, "log", "-1", "--format=%H", "--grep", "A round 2", "origin/master")
        check(
            "a peer turn landing between B's check and its push stops B (exit 7)",
            code == 7 and "landed during publication" in out and a2[:12] in out,
            out[-400:],
        )
        check(
            "B's draft is kept (rebased on A's turn) and nothing was acknowledged",
            (b / f"{EX}/2026-12-11-0125-seat-b-t25.md").exists()
            and git(b, "log", "-1", "--format=%s") == "exchange(seat-c): B round 2"
            and not remote(b, "refs/heads/exchange/seat-b/ack/" + c_turn[:12]),
            out[-200:],
        )
        code, out = pub(b, "seat-b", "b2", None, acks=(c_turn,), seen=a2)
        b2 = landed(out)
        check(
            "B's retried publication lands; its claims moved to the landed commit",
            code == 0
            and b2
            and remote(b, "refs/heads/exchange/seat-b/round/2") == b2
            and remote(b, "refs/heads/exchange/seat-b/ack/" + c_turn[:12]),
            out[-300:],
        )
        head0 = remote(b, "refs/heads/master")
        code, out = pub(b, "seat-b", "b2", None, acks=(c_turn,), seen=a2)
        check(
            "publishing again after landing is refused and master is unchanged",
            code in (3, 8) and remote(b, "refs/heads/master") == head0,
            out[-300:],
        )

        # --- restart from durable state: B's session vanishes without `end` ----------------
        expire_lease(b, "seat-b")
        sync(b)
        code, out = relay(b, "begin", "--seat", "seat-b", "--session", "b3")
        check(
            "a new B session resumes from the refs alone: round 3 from B's round-2 turn",
            code == 0 and f"round 3 from {b2[:12]}" in out,
            out[:300],
        )

        # === round 3: C publishes, B passes, A's lease expires, then A passes ================
        sync(c)
        relay(c, "begin", "--seat", "seat-c", "--session", "c3")
        write_turn(c, "seat-c", 26, "q-c3")
        git(c, "add", "-A")
        git(c, "commit", "-q", "-m", "exchange(open): C round 3")
        code, out = pub(c, "seat-c", "c3", None, seen=b2)
        c3 = landed(out)
        relay(c, "end", "--seat", "seat-c", "--session", "c3")
        head0 = remote(b, "refs/heads/master")
        acks0 = remote_list(b, "refs/heads/exchange/seat-b/ack/")
        code, out = relay(
            b,
            "pass",
            "--seat",
            "seat-b",
            "--session",
            "b3",
            "--enabled",
            "true",
            "--expires",
            "2099-01-01T00:00:00Z",
            "--note",
            "nothing useful this round",
        )
        check(
            "B passes without filler: no journal commit, no acknowledgement",
            code == 0
            and "PASSED round 3" in out
            and remote(b, "refs/heads/master") == head0
            and remote_list(b, "refs/heads/exchange/seat-b/ack/") == acks0,
            out,
        )
        code, out = relay(
            b,
            "pass",
            "--seat",
            "seat-b",
            "--session",
            "b3",
            "--enabled",
            "true",
            "--expires",
            "2099-01-01T00:00:00Z",
        )
        check("a second pass in the same round is refused", code in (3, 8), out)
        relay(b, "end", "--seat", "seat-b", "--session", "b3")
        sync(a)
        relay(a, "begin", "--seat", "seat-a", "--session", "a3")
        expire_lease(a, "seat-a")
        code, out = relay(c, "begin", "--seat", "seat-c", "--session", "c4")
        check(
            "A's expired lease does not release the barrier; it is shown as blocking",
            code == 8 and "seat-a: lease expired" in out,
            out[-300:],
        )
        code, out = relay(c, "wait", "--seat", "seat-c", "--interval", "1", "--timeout", "3")
        check(
            "C's wait keeps holding and names the expired seat",
            code == 10 and "lease expired" in out,
            out[-300:],
        )
        sync(a)
        code, out = relay(a, "begin", "--seat", "seat-a", "--session", "a4")
        write_turn(a, "seat-a", 27, "q-a4")
        git(a, "add", "-A")
        git(a, "commit", "-q", "-m", "exchange(open): A paused")
        code, out = pub(a, "seat-a", "a4", None, seen=c3, enabled="false")
        check(
            "A paused by the owner: publication refused (exit 5), round still open",
            code == 5 and json.loads(relay(c, "round")[1])["round"] == 3,
            out[-300:],
        )
        git(a, "reset", "-q", "--hard", "origin/master")
        ar = "refs/heads/exchange/seat-a/round/3"
        master_before = remote(a, "refs/heads/master")
        acks_before = remote_list(a, "refs/heads/exchange/seat-a/ack/")
        opts = ("pass", "--seat", "seat-a", "--session", "a4")
        code, out = relay(a, *opts)
        check("pass requires explicit owner state and expiry", code == 2 and not remote(a, ar), out)
        for enabled, expires, why in (
            ("false", "2099-01-01T00:00:00Z", "owner pause"),
            ("true", "2000-01-01T00:00:00Z", "expired at"),
        ):
            code, out = relay(a, *opts, "--enabled", enabled, "--expires", expires)
            check(
                f"A cannot pass while {why}, even with a live turn lease",
                code == 5
                and why in out
                and not remote(a, ar)
                and remote(a, "refs/heads/master") == master_before
                and remote_list(a, "refs/heads/exchange/seat-a/ack/") == acks_before
                and json.loads(relay(c, "round")[1])["round"] == 3,
                out,
            )
        code, out = relay(a, *opts, "--enabled", "true", "--expires", "2099-01-01T00:00:00Z")
        check("A, restarted, passes; round 3 completes", code == 0, out)
        relay(a, "end", "--seat", "seat-a", "--session", "a4")
        st = json.loads(relay(c, "round")[1])
        check(
            "round 4 starts from C's round-3 turn (passes add nothing to the journal)",
            st["round"] == 4 and st["start"] == c3,
            json.dumps(st)[:300],
        )
        hist = {h["round"]: {s: d["kind"] for s, d in h["done"].items()} for h in st["history"]}
        check(
            "round history records who completed each round and how (for later comparison)",
            hist
            == {
                1: {"seat-a": "turn", "seat-b": "turn", "seat-c": "turn"},
                2: {"seat-a": "turn", "seat-b": "turn", "seat-c": "turn"},
                3: {"seat-a": "pass", "seat-b": "pass", "seat-c": "turn"},
            }
            and all("time" in d for h in st["history"] for d in h["done"].values()),
            json.dumps(hist),
        )
        check(
            "no pass reached master",
            not git(c, "log", "--grep", "exchange pass", "origin/master", "--format=%H"),
        )

        # A/B compatibility after activation: legacy pair traffic unchanged for A and B
        sync(a)
        y = commit(a, "exchange(seat-b): ordinary A to B [wake 000000000000]")
        sync(b)
        boxb, boxc = inbox(b, "seat-b"), inbox(c, "seat-c")
        check(
            "after activation an ordinary A→B turn reaches B and not C",
            y in {x["sha"] for x in boxb["addressed"]}
            and y not in {x["sha"] for x in boxc["addressed"]},
        )
    finally:
        if args.keep:
            print("fixture kept at", tmp)
        else:
            shutil.rmtree(tmp, ignore_errors=True)
    print(f"\n{len(FAILS)} failed" if FAILS else "\nall checks passed")
    return 1 if FAILS else 0


if __name__ == "__main__":
    sys.exit(main())
