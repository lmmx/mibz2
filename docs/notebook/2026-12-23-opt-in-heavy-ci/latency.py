"""Queue latency of this repository's Actions jobs, from the API's own timestamps.

    latency.py fetch START END OUT.tsv     every job of every run created in [START, END] (UTC, ISO)
    latency.py report FILE.tsv[.gz] [...]  per window: runs, jobs, runner minutes and waits
    latency.py merged FILE.tsv[.gz]        pull request minutes: light, and heavy at merged and other heads
    latency.py repeats FILE.tsv[.gz]       heavy minutes that passed again on a branch, and how many
                                           .github/ci_scope.py proves redundant (from the root;
                                           fetches the heads)

A job's wait is started_at - created_at. A job cancelled before a runner took it has no wait: it is
counted apart, with how long it stood in the queue. Skipped jobs never queue and are left out.
Superseded attempts are included (filter=all). Read-only; `gh` supplies the credentials.
"""
import concurrent.futures as cf
import csv
import datetime as dt
import gzip
import json
import os
import subprocess
import sys

REPO = "lmmx/mibz2"
LIGHT = {"frontier.yml", "no-ai-attribution.yml", "pre-commit.yml", "ready.yml"}
FIELDS = ["run", "event", "workflow", "branch", "head", "run_created", "job", "conclusion",
          "created", "started", "completed", "runner", "labels"]


def api(path):
    for attempt in range(4):
        got = subprocess.run(["gh", "api", path], capture_output=True, text=True)
        if got.returncode == 0:
            return json.loads(got.stdout)
    raise SystemExit(f"{path}: {got.stderr.strip()}")


def when(text):
    return dt.datetime.fromisoformat(text.replace("Z", "+00:00"))


def runs(start, end):
    """Every run created in the window. A search returns at most 1,000, so go hour by hour."""
    lo, hi, found = when(start), when(end), {}
    while lo < hi:
        up = min(lo + dt.timedelta(hours=1), hi)
        span = f"{lo:%Y-%m-%dT%H:%M:%SZ}..{up:%Y-%m-%dT%H:%M:%SZ}"
        page = 1
        while True:
            got = api(f"repos/{REPO}/actions/runs?created={span}&per_page=100&page={page}")
            found.update((r["id"], r) for r in got["workflow_runs"])
            if page * 100 >= got["total_count"]:
                break
            page += 1
            assert page <= 10, "more than 1,000 runs in an hour"
        lo = up
    return list(found.values())


def jobs(run):
    out, page = [], 1
    while True:
        got = api(f"repos/{REPO}/actions/runs/{run['id']}/jobs?filter=all&per_page=100&page={page}")
        out += got["jobs"]
        if len(out) >= got["total_count"] or not got["jobs"]:
            break
        page += 1
    return [[run["id"], run["event"], run["path"].split("/")[-1], run["head_branch"], run["head_sha"],
             run["created_at"], j["name"], j["conclusion"] or j["status"], j["created_at"],
             j["started_at"] or "", j["completed_at"] or "", j["runner_id"] or 0,
             ",".join(j["labels"])] for j in out]


def fetch(start, end, out):
    listed = runs(start, end)
    with cf.ThreadPoolExecutor(16) as pool:
        rows = [row for got in pool.map(jobs, listed) for row in got]
    with open(out, "w", newline="") as f:
        w = csv.writer(f, delimiter="\t")
        w.writerow(FIELDS)
        w.writerows(sorted(rows, key=lambda r: (r[8], r[0], r[6])))
    print(f"{len(listed)} runs, {len(rows)} jobs -> {out}")


def q(values, p):
    values = sorted(values)
    return values[min(len(values) - 1, int(p * len(values)))] if values else float("nan")


def read(path):
    with (gzip.open if path.endswith(".gz") else open)(path, "rt", newline="") as f:
        return [r for r in csv.DictReader(f, delimiter="\t") if r["conclusion"] != "skipped"]


def work(r):
    if r["runner"] == "0" or not (r["started"] and r["completed"]):
        return 0
    return (when(r["completed"]) - when(r["started"])).total_seconds() / 60


def is_light(r):
    return r["workflow"] in LIGHT or r["job"].startswith("pre-commit")


def repeats(path):
    """A pass counts as redundant if nothing between the two heads can reach the decoder suite."""
    sys.path.insert(0, ".github")
    import ci_scope
    last, again = {}, []
    for r in sorted(read(path), key=lambda r: r["created"]):
        if r["event"] != "pull_request" or is_light(r) or r["conclusion"] != "success":
            continue
        key = (r["branch"], r["workflow"], r["job"])
        if last.get(key, r["head"]) != r["head"]:
            again.append((last[key], r["head"], work(r)))
        last[key] = r["head"]
    subprocess.run(["git", "fetch", "-q", "--no-tags", "origin", *{h for a, b, _ in again for h in (a, b)}], check=True)
    live, unread = ci_scope.live_recipe_inputs("HEAD", os.getcwd()), ci_scope.unread_inputs(("HEAD",), os.getcwd())
    full = {}
    for a, b, _ in again:
        if (a, b) not in full:
            raw = subprocess.run(["git", "diff", "--name-only", "--no-renames", "-z", a, b], capture_output=True, check=True)
            paths = [os.fsdecode(x) for x in raw.stdout.split(b"\0") if x]
            full[a, b] = bool(paths) and ci_scope.select(paths, live, unread)[0]
    print(f"passed again at a later head: {len(again)} jobs, {sum(m for *_, m in again):.0f} runner min")
    print(f"of which provably redundant: {sum(m for a, b, m in again if not full[a, b]):.0f} runner min")


def merged(path):
    rows = [r for r in read(path) if r["event"] == "pull_request"]
    first, heads, page = min(r["created"] for r in rows), set(), 1
    while True:
        got = api(f"repos/{REPO}/pulls?state=closed&sort=updated&direction=desc&per_page=100&page={page}")
        heads |= {p["head"]["sha"] for p in got if p["merged_at"]}
        if len(got) < 100 or got[-1]["updated_at"] < first:
            break
        page += 1
    for name, take in (("light", is_light), ("heavy, merged heads", lambda r: not is_light(r) and r["head"] in heads),
                       ("heavy, other heads", lambda r: not is_light(r) and r["head"] not in heads)):
        got = [r for r in rows if take(r)]
        print(f"{name:22}{len({r['head'] for r in got}):5} heads{len(got):7} jobs{sum(map(work, got)):8.0f} runner min")


def report(path):
    rows = read(path)
    print(f"\n{path}: {len({r['run'] for r in rows})} runs that ran a job")
    wait = lambda r: (when(r["started"]) - when(r["created"])).total_seconds() / 60
    groups = {"all": rows}
    for event in ("pull_request", "push", "schedule", "workflow_dispatch"):
        groups[event] = [r for r in rows if r["event"] == event]
    groups["run-signal.yml"] = [r for r in rows if r["workflow"] == "run-signal.yml"]
    groups["macOS jobs"] = [r for r in rows if "macos" in r["labels"]]
    print(f"{'':18}{'jobs':>7}{'no runner':>11}{'runner min':>12}{'wait p50':>10}{'p90':>8}{'p99':>8}{'max':>8}  (min)")
    for name, got in groups.items():
        took = [r for r in got if r["runner"] != "0" and r["started"]]
        waits = [wait(r) for r in took]
        print(f"{name:18}{len(got):7}{len(got) - len(took):11}{sum(map(work, took)):12.0f}"
              f"{q(waits, .5):10.1f}{q(waits, .9):8.1f}{q(waits, .99):8.1f}{max(waits, default=float('nan')):8.1f}")
    marks = []
    for r in rows:
        end = r["started"] if r["runner"] != "0" else r["completed"]
        if end and when(end) > when(r["created"]):
            marks += [(when(r["created"]), 1), (when(end), -1)]
    depth = peak = 0
    at = None
    for t, d in sorted(marks):
        depth += d
        if depth > peak:
            peak, at = depth, t
    print(f"most jobs waiting at once: {peak} at {at:%Y-%m-%d %H:%M} UTC" if at else "nothing waited")


if __name__ == "__main__":
    if sys.argv[1:2] == ["fetch"] and len(sys.argv) == 5:
        fetch(*sys.argv[2:])
    elif sys.argv[1:2] == ["report"] and len(sys.argv) > 2:
        for p in sys.argv[2:]:
            report(p)
    elif sys.argv[1:2] == ["merged"] and len(sys.argv) == 3:
        merged(sys.argv[2])
    elif sys.argv[1:2] == ["repeats"] and len(sys.argv) == 3:
        repeats(sys.argv[2])
    else:
        raise SystemExit(__doc__)
