#!/usr/bin/env python3
"""Reproduce a frozen delta-document census; counts are not agent time or cost."""

import argparse
from collections import Counter
import csv
import io
import json
from pathlib import Path
import re
import subprocess
import tarfile
import tomllib

PIN = "98be9c4809c1a2c5aa85bd4bf70f366837c6141f"
START_DATE = "2026-11-26"
END_DATE = "2026-12-01"


def git(repo, *args):
    return subprocess.check_output(["git", "-C", str(repo), *args])


def discover_repo(explicit=None):
    """Use an explicit checkout, the working directory, or the script's checkout."""
    candidates = [Path(explicit)] if explicit else [Path.cwd(), Path(__file__).resolve().parent]
    for candidate in candidates:
        result = subprocess.run(
            ["git", "-C", str(candidate), "rev-parse", "--show-toplevel"],
            text=True,
            capture_output=True,
        )
        if result.returncode == 0:
            return Path(result.stdout.strip())
    raise ValueError("Cannot discover a Git checkout; supply --repo /path/to/mibz2.")


def parse_args(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument(
        "--repo", type=Path, help="mibz2 checkout (default: discover from cwd or script location)"
    )
    parser.add_argument(
        "--output",
        type=Path,
        default=Path.cwd() / "allocation-census-output",
        help="destination directory (default: ./allocation-census-output)",
    )
    args = parser.parse_args()
    try:
        args.repo = discover_repo(args.repo)
    except ValueError as exc:
        parser.error(str(exc))
    args.output.mkdir(parents=True, exist_ok=True)
    return args


def collect_rows(repo):
    # Read only the fixed commit, never the checkout's current files.
    blob = git(
        repo,
        "archive",
        PIN,
        "frontier/deltas",
        "frontier/claims",
        "frontier/blog",
        "frontier/ledger.tsv",
    )
    with tarfile.open(fileobj=io.BytesIO(blob)) as archive:
        files = {
            member.name: archive.extractfile(member).read().decode("utf-8")
            for member in archive
            if member.isfile()
        }
    claims = {}
    for name, text in files.items():
        if name.startswith(("frontier/claims/", "frontier/blog/")) and name.endswith(".toml"):
            try:
                claims[Path(name).stem] = tomllib.loads(text)
            except tomllib.TOMLDecodeError:
                pass

    # First appearance on the pinned first-parent history is integration, not work time.
    creation = {}
    commit = None
    history = git(
        repo,
        "log",
        "--first-parent",
        "--diff-filter=A",
        "--format=COMMIT\t%H\t%cI",
        "--name-only",
        PIN,
        "--",
        "frontier/deltas",
    ).decode("utf-8")
    for line in history.splitlines():
        if line.startswith("COMMIT\t"):
            _, sha, date = line.split("\t")
            commit = (sha, date)
        elif line.startswith("frontier/deltas/") and commit:
            creation[line] = commit

    rows = []
    for name, text in files.items():
        if (
            not name.startswith("frontier/deltas/")
            or not START_DATE <= Path(name).name[:10] <= END_DATE
        ):
            continue
        header = dict(re.findall(r"^(claim|by|outcome|evidence):\s*(.*)$", text, re.M))
        claim_id = header.get("claim", "?").strip()
        claim = claims.get(claim_id, {})
        utility_matches = re.findall(r"^\*\*Utility:\*\*\s*([0-3])(?:\s*/\s*3)?\b(.*)$", text, re.M)
        # Missing or repeated Utility fields are unknown, as in the original census.
        utility = int(utility_matches[0][0]) if len(utility_matches) == 1 else None
        found = re.search(
            r"^\*\*(?:What I found|What was found|What changed|What I did|Finding|Result|What was asked):\*\*\s*(.*)$",
            text,
            re.M,
        )
        paths = claim.get("owned_paths", [])
        labels = []
        if any(
            p.startswith(
                (
                    "frontier/tools/",
                    "tests/test_frontier",
                    "tests/test_swarm",
                    "tests/test_pressure_relief",
                    "tests/test_continuation",
                )
            )
            for p in paths
        ):
            labels.append("regulation_tooling")
        if any(p.startswith("src/") and not p.startswith("src/python") for p in paths):
            labels.append("decoder_source")
        if any(p.startswith(("bench/", ".just/", "tests/ideal_oracles")) for p in paths):
            labels.append("measurement_validation")
        if any(
            p.startswith(
                ("research/permutation", "research/bwt", "frontier/atlas/", "research/labelled")
            )
            for p in paths
        ):
            labels.append("mathematical_research")
        if any(p.startswith(("python/", "src/python")) for p in paths):
            labels.append("interface_delivery")
        if claim_id.startswith("release-") and claim.get("kind") == "ops":
            labels.append("release")
        sha, date = creation.get(name, ("", ""))
        rows.append(
            {
                "path": name,
                "date_label": Path(name).name[:10],
                "integration_date": date,
                "integration_commit": sha,
                "claim": claim_id,
                "kind": claim.get("kind", ""),
                "title": claim.get("title", ""),
                "owned_paths": paths,
                "surface_labels": labels,
                "by": header.get("by", ""),
                "outcome": header.get("outcome", ""),
                "evidence": header.get("evidence", ""),
                "utility": utility,
                "utility_reason": utility_matches[0][1].strip()
                if len(utility_matches) == 1
                else "",
                "summary": found.group(1) if found else "",
                "body": text,
            }
        )
    return sorted(rows, key=lambda row: row["path"])


def write_json(path, value, *, ensure_ascii=True):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=ensure_ascii) + "\n", encoding="utf-8")


def write_census(rows, output):
    write_json(output / "delta_records.json", rows, ensure_ascii=False)
    fields = [
        "path",
        "date_label",
        "integration_date",
        "integration_commit",
        "claim",
        "kind",
        "title",
        "surface_labels",
        "outcome",
        "utility",
        "utility_reason",
        "summary",
    ]
    with (output / "delta_records.csv").open("w", encoding="utf-8", newline="") as stream:
        writer = csv.DictWriter(stream, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        for row in rows:
            writer.writerow(
                {
                    key: ";".join(row[key]) if isinstance(row[key], list) else row[key]
                    for key in fields
                }
            )
    summary = {
        "snapshot": PIN,
        "unit": "delta file, selected by YYYY-MM-DD filename; not a session/hour/token",
        "n": len(rows),
        "by_date": dict(Counter(row["date_label"] for row in rows)),
        "utility": dict(Counter(row["utility"] for row in rows)),
        "surface_labels_multilabel": dict(
            Counter(label for row in rows for label in row["surface_labels"])
        ),
        "without_selected_surface_label": sum(not row["surface_labels"] for row in rows),
        "unique_claim_headers": len(set(row["claim"] for row in rows)),
        "outcomes": dict(Counter(row["outcome"] for row in rows)),
        "creation_outside_label_window": [
            row["path"]
            for row in rows
            if not START_DATE <= row["integration_date"][:10] <= END_DATE
        ],
    }
    write_json(output / "summary.json", summary)
    return summary


def main():
    args = parse_args(__doc__)
    rows = collect_rows(args.repo)
    summary = write_census(rows, args.output)
    print(json.dumps(summary, indent=2))
    for index, row in enumerate(row for row in rows if row["date_label"] == END_DATE):
        print(
            f"{index + 1:02} {Path(row['path']).name} | {row['claim']} | u={row['utility']} | {row['summary'][:160]}"
        )


if __name__ == "__main__":
    main()
