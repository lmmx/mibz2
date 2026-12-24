"""Render outstanding claim flows between two first-parent Git revisions."""

import argparse
from collections import Counter
from pathlib import Path
import csv
from datetime import datetime, timezone
import json
import subprocess
import tomllib

from claim_categories import DETAIL, group

CLAIMS = "frontier/claims"
TERMINAL = {"done", "dropped"}
LABELS = [
    "Decoder research / proofs",
    "Decoder implementation / API",
    "Benchmarks / measurement",
    "Swarm / workstation ops",
    "Release prep / publication",
    "Standalone writing / docs",
]


def git(*args):
    return subprocess.check_output(["git", *args]).decode()


def read_tree(ref, cache):
    cards = {}
    for line in git("ls-tree", ref, CLAIMS + "/").splitlines():
        meta, name = line.split("\t", 1)
        _, kind, blob = meta.split()
        if kind != "blob" or not name.endswith(".toml"):
            continue
        if blob not in cache:
            cache[blob] = tomllib.loads(git("cat-file", "blob", blob))
        card = cache[blob]
        if card["id"] in cards:
            raise ValueError(f"Duplicate claim ID: {card['id']}")
        cards[card["id"]] = card["kind"], card["status"]
    return cards


def measure(start, end):
    history = git("rev-list", "--first-parent", end).splitlines()
    if start not in history:
        raise ValueError("--from must be on the first-parent chain of --to")
    commits = git(
        "log",
        "--full-history",
        "--reverse",
        "--first-parent",
        "--format=%H",
        f"{start}..{end}",
        "--",
        CLAIMS,
    ).splitlines()
    cache = {}
    first = prior = read_tree(start, cache)
    kinds = {i: k for i, (k, _) in first.items()}
    adds, exits = Counter(), Counter()
    for sha in commits:
        now = read_tree(sha, cache)
        kinds.update({i: k for i, (k, _) in now.items()})
        for i in prior.keys() | now.keys():
            old = prior.get(i, (None, None))[1]
            new = now.get(i, (None, None))[1]
            if old is None and new is not None or old in TERMINAL and new not in TERMINAL | {None}:
                adds[i] += 1
            if (
                new in TERMINAL
                and old not in TERMINAL
                or new is None
                and old not in TERMINAL | {None}
            ):
                exits[i] += 1
        prior = now
    final = read_tree(end, cache)
    assert final == prior, "A claim-changing commit was not replayed"
    rows = {g: [0, 0, 0, 0] for g in DETAIL}
    for i in kinds:
        key = group(i, kinds, detail=True)
        rows[key][0] += i in first and first[i][1] not in TERMINAL
        rows[key][1] += adds[i]
        rows[key][2] += exits[i]
        rows[key][3] += i in final and final[i][1] not in TERMINAL
    assert all(a + b - c == d for a, b, c, d in rows.values()), rows
    return list(rows.values())


def render(rows, note, stamps, out):
    import matplotlib

    matplotlib.use("Agg")
    import matplotlib.pyplot as p

    bg, ink, soft, grid, blue = "#f8f8f5", "#162337", "#506079", "#d6dce3", "#2350c9"
    p.rcParams.update({"font.family": "DejaVu Sans", "text.color": ink})
    f = p.figure(figsize=(10, 7.5), facecolor=bg)
    f.text(0.10, 0.94, note.get("title", "Claim backlog balance sheet"), fontsize=26, weight="bold")
    f.text(
        0.10,
        0.896,
        f"{stamps[0]} to {stamps[1]} UTC  ·  first-parent claim history",
        fontsize=12,
        color=soft,
    )
    a = f.add_axes([0.085, 0.29, 0.75, 0.53])
    a.axis("off")
    a.set(xlim=(0, 10), ylim=(-0.5, 7.8))
    cols = [4.65, 6, 7.35, 8.85]
    for x, t in zip(cols, ["Start", "Added", "Exited", "Now"]):
        a.text(x, 7.35, t, ha="center", fontsize=12, weight="bold", color=soft)
    a.text(
        10.2, 7.35, "Open load", ha="center", fontsize=11, weight="bold", color=soft, clip_on=False
    )
    most = max(1, max(row[3] for row in rows))
    for i, (label, counts) in enumerate(zip(LABELS, rows)):
        y = 6.52 - i
        if i % 2 == 0:
            a.axhspan(y - 0.43, y + 0.43, color="#ecefed", zorder=0)
        a.text(0.17, y, label, va="center", fontsize=12.2)
        a.plot([9.36, 11.04], [y, y], lw=5, color=grid, solid_capstyle="round", clip_on=False)
        if counts[3]:
            a.plot(
                [9.36, 9.36 + 1.68 * counts[3] / most],
                [y, y],
                lw=5,
                color=blue,
                solid_capstyle="round",
                clip_on=False,
            )
        for x, value in zip(cols, counts):
            a.text(
                x,
                y,
                str(value),
                ha="center",
                va="center",
                fontsize=13,
                color=ink if x == cols[-1] else soft,
                weight="bold" if x == cols[-1] else "normal",
            )
    a.hlines(0.99, 0.10, 9.87, color=grid, lw=1.2)
    a.text(0.17, 0.36, "Total outstanding", weight="bold", va="center", fontsize=13)
    for x, column in zip(cols, zip(*rows)):
        a.text(x, 0.36, str(sum(column)), va="center", ha="center", fontsize=16, weight="bold")
    if note.get("milestones"):
        f.text(0.10, 0.235, "What moved outside the claim counts", fontsize=15, weight="bold")
        for y, (label, text), color in zip(
            [0.184, 0.14, 0.096], note["milestones"], ["#077e6e", blue, "#b36025"]
        ):
            f.text(0.10, y, label, fontsize=10, weight="bold", color=color)
            f.text(0.27, y, text, fontsize=11.3)
    f.text(
        0.10,
        0.037,
        "Top-level claim cards only. Holds, PRs, peer starts and effort are not claims.",
        fontsize=9.7,
        color=soft,
    )
    f.savefig(out, dpi=165, facecolor=bg)
    p.close(f)


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--from", dest="start", required=True)
    p.add_argument("--to", dest="end", default="origin/master")
    p.add_argument("--out", type=Path, default=Path("claim-backlog-balance-sheet.png"))
    p.add_argument(
        "--notes", type=Path, help="Optional JSON file with separately verified milestone captions"
    )
    args = p.parse_args()
    if git("rev-parse", "--is-shallow-repository").strip() == "true":
        p.error("full Git history required")
    refs = [git("rev-parse", ref + "^{commit}").strip() for ref in (args.start, args.end)]
    stamps = [
        datetime.fromtimestamp(int(git("show", "-s", "--format=%ct", ref)), timezone.utc).strftime(
            "%d %b %H:%M"
        )
        for ref in refs
    ]
    notes = json.loads(args.notes.read_text()) if args.notes else {}
    rows = measure(*refs)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    with args.out.with_suffix(".csv").open("w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["category", "start", "added", "exited", "end", "start_commit", "end_commit"])
        w.writerows([[key, *r, *refs] for key, r in zip(DETAIL, rows)])
    render(rows, notes, stamps, args.out)


if __name__ == "__main__":
    main()
