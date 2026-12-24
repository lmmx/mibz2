"""Record released Wikidata ×4 comparisons from the workstation evidence branch.

Fetch origin/evidence, master and the release tags first. Run with --require vX.Y.Z
during release readback. Only successful, checksummed, two-tag attempts are recorded.
"""

from __future__ import annotations

import argparse
import hashlib
import io
import itertools
import json
import math
import re
import subprocess
import tarfile
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RECORDS = ROOT / "bench/release-decode-parallel-x4"
RECIPE = "bench-release-decode-parallel-x4"
TAG = re.compile(r"v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)")
SHA = re.compile(r"[a-f0-9]{40}")
ATTEMPT = re.compile(r"\d{8}T\d{6}Z-[a-f0-9]{12}")
BUNDLE = re.compile(r"release-scaling/(decode-parallel-\d{8}T\d{6}Z)\.tar\.gz")
CORPORA = {
    "wikidata": (
        11854933,
        "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915",
        209700196,
        "a8830caee5c511a6",
    ),
    "wikidata-x4": (
        47419732,
        "0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e",
        838800784,
        "0bb184f44d120804",
    ),
}


def git(*args: str) -> bytes:
    return subprocess.check_output(["git", *args], cwd=ROOT, stderr=subprocess.PIPE)


def require(condition, message: str) -> None:
    if not condition:
        raise ValueError(message)


def version(tag: str) -> tuple[int, ...]:
    return tuple(map(int, tag.removeprefix("v").split(".")))


def release_tags(start: dict) -> list[str]:
    args = start["args"].split()
    if len(args) < 2 or not all(TAG.fullmatch(t) for t in args[:2]):
        return []
    return args[:2]


def verify_pin(start: dict, tags: list[str]) -> list[str]:
    """Verify the queued tag object identities against the actual release refs."""
    pin = start["pin"]
    commits = [
        git("rev-parse", "--verify", f"refs/tags/{t}^{{commit}}").decode().strip() for t in tags
    ]
    refs = dict(zip(tags, commits, strict=True))
    queue = git("show", f"{pin}:bench/workstation-queue.txt").decode()
    args = "args=" + ",".join(start["args"].split())
    for line in queue.splitlines():
        words = line.split()
        if words[:2] == [RECIPE, "master"] and args in words[2:5]:
            pinned = next((w for w in words[2:6] if w.startswith("refs=")), "refs=")
            if dict(p.split("@") for p in pinned[5:].split(",") if p) == refs:
                break
    else:
        raise ValueError("no matching released-tag pins in the workstation queue")
    for tag, commit in refs.items():
        cargo = tomllib.loads(git("show", f"{commit}:Cargo.toml").decode())
        require(cargo["package"]["version"] == tag[1:], f"{tag} package version mismatch")
    return commits


def read_archive(archive: bytes, stem: str) -> dict[str, bytes]:
    """Read the expected files without extracting paths or following archive links."""
    wanted = {
        "console.log",
        "commit.txt",
        "toolchain.txt",
        "runs.jsonl",
        "recorded/runs.jsonl",
        "recorded/meta.json",
        "recorded/env.json",
    }
    files = {}
    with tarfile.open(fileobj=io.BytesIO(archive), mode="r:gz") as tar:
        for member in tar:
            if member.name.startswith(stem + "/") and member.name[len(stem) + 1 :] in wanted | {
                "dispatch.txt"
            }:
                name = member.name[len(stem) + 1 :]
                require(
                    member.isfile() and member.size <= 64 * 1024 * 1024 and name not in files,
                    f"invalid archive member {name}",
                )
                files[name] = tar.extractfile(member).read()
    require(wanted <= files.keys(), "incomplete archive")
    return files


def validate(archive: bytes, source: dict) -> dict:
    """Return verified samples, keeping the timing and placement contracts explicit."""
    start, end, evidence = (source[k] for k in ("started", "ended", "evidence"))
    tags = release_tags(start)
    require(tags and version(tags[0]) > version(tags[1]), "expected two ordered release tags")
    attempt = start["attempt"]
    pin = start["pin"]
    require(
        SHA.fullmatch(pin)
        and ATTEMPT.fullmatch(attempt.removeprefix(RECIPE + "/"))
        and attempt == f"{RECIPE}/{attempt.split('/')[-1]}"
        and attempt.endswith("-" + pin[:12]),
        "invalid attempt identity",
    )
    for event, receipt in zip(
        ("started", "ended", "evidence"), (start, end, evidence), strict=True
    ):
        require(
            receipt["event"] == event and receipt["schema"] == 1 and receipt["attempt"] == attempt,
            "mismatched receipts",
        )
    require(
        start["repo"] == evidence["repo"] == "lmmx/mibz2"
        and start["branch"] == "master"
        and start["recipe"] == end["recipe"] == RECIPE
        and end["pin"] == pin
        and end["started_at"] == start["started_at"] < end["ended_at"]
        and end["exit"] == 0
        and end["outcome"] == "passed",
        "unsuccessful workstation attempt",
    )
    match = BUNDLE.fullmatch(evidence["bundle"])
    require(match and SHA.fullmatch(evidence["evidence_commit"]), "invalid evidence reference")
    digest = hashlib.sha256(archive).hexdigest()
    require(
        len(archive) == evidence["size"] and digest == evidence["sha256"] == source["sidecar"],
        "archive size or SHA-256 mismatch",
    )
    files = read_archive(archive, match[1])
    require(files["commit.txt"].decode().strip() == pin, "archive recipe pin mismatch")
    new, old = tags
    commits = source["commits"]
    require(len(commits) == 2 and all(SHA.fullmatch(c) for c in commits), "invalid tag commit")
    console = files["console.log"].decode().splitlines()
    require(
        console[:2]
        == [
            f"bench-release-decode-parallel: {new} against {old} (whole-output decode_parallel)",
            "release commits: " + " ".join(commits),
        ],
        "archive build commits or entry point mismatch",
    )
    meta = json.loads(files["recorded/meta.json"])
    env = json.loads(files["recorded/env.json"])
    arms = meta["arms"]
    ref = "mibz2-whole"
    old_arms = [
        a
        for a in arms
        if a.startswith(ref + "@/") and a.endswith(f"/build-{old}/target/release/examples/ab")
    ]
    require(
        len(old_arms) == 1 and arms == {ref: new[1:], old_arms[0]: old[1:]} and meta["ref"] == ref,
        "archive arms do not match both release binaries",
    )
    require(
        any(
            s.startswith("bench-release-decode-parallel: current comparison driven by /")
            and s.endswith(f"/build-{new}/target/release/examples/ab")
            for s in console
        ),
        "archive driver does not match the newer release binary",
    )
    require(
        meta["cpu"] == start["host"]
        and meta["cpus"] == env["cpus"]
        and meta["cores"] == env["cores"]
        and env["cpu_quota"] is None,
        "machine or CPU quota mismatch",
    )
    require(not env["throttling"], "machine reports CPU throttling")
    for name, (size, sha, _, _) in CORPORA.items():
        require(meta["files"][name] == {"bytes": size, "sha256": sha}, f"unexpected {name} input")
    require(files["runs.jsonl"] == files["recorded/runs.jsonl"], "raw and recorded rows differ")
    threads, rounds = meta["threads"], meta["rounds"]
    require(
        type(rounds) is int
        and rounds >= 2
        and threads
        and all(type(t) is int and t > 0 for t in threads)
        and len(set(threads)) == len(threads),
        "invalid paired grid",
    )
    unrestricted = meta["note"].startswith("Unrestricted (every online CPU, no held spinner).")
    online = {int(cpu) for core in env["core_cpus"] for cpu in core.split(",")}
    require(len(online) == env["cpus"], "incomplete CPU topology")
    expected = set(itertools.product(CORPORA, threads, range(rounds), arms))
    affinity = {}
    samples = {t: {v: [] for v in arms.values()} for t in sorted(threads)}
    rows = [json.loads(line) for line in files["runs.jsonl"].splitlines()]
    for row in sorted(rows, key=lambda r: r["round"]):
        name, t, r, arm = key = (row["corpus"], row["threads"], row["round"], row["arm"])
        require(key in expected, "unexpected or duplicate row")
        expected.remove(key)
        _, _, size, digest = CORPORA[name]
        require(
            row["schema"] == "ab-child/2"
            and row["termination"] == "success"
            and row["parallel"] is True
            and row["err"] == ""
            and row["out"] == size
            and row["hash"] == digest,
            "failed or mismatched output",
        )
        for field in ("read_s", "api_s", "verify_s", "wall"):
            value = row[field]
            require(
                type(value) in (int, float) and math.isfinite(value) and value > 0,
                f"invalid {field} sample",
            )
        require(
            row["api_s"] + row["verify_s"] + row["read_s"] <= row["wall"] + 0.0001,
            "API, input read and verification spans do not fit inside process wall time",
        )
        cpus = online if row["cpus"] == "all" else {int(c) for c in row["cpus"].split(",")}
        require(
            bool(cpus) and cpus <= online and affinity.setdefault(t, cpus) == cpus,
            "inconsistent CPU affinity within a thread count",
        )
        if unrestricted:
            require(
                cpus == online
                and row["prespin"]["cpus"] == len(online)
                and row["prespin"]["pin_failed"] == 0,
                "unexpected unrestricted placement",
            )
        if name == "wikidata-x4":
            samples[t][arms[arm]].append(row["api_s"])
    require(not expected, "missing paired rows")
    require(
        unrestricted or any(cpus != online for cpus in affinity.values()),
        "placement is neither unrestricted nor a pinned sweep",
    )
    # Keep different machine topologies and clock policies apart. The legacy pinned sweep also
    # has different affinities by thread, even where the 20-thread cell could use every CPU.
    placement = "Unrestricted" if unrestricted else "Pinned sweep"
    machine = env["machine"]
    contract = [
        meta["cpu"],
        env["core_cpus"],
        placement,
        *(machine[k] for k in ("cpufreq_driver", "governor", "epp", "turbo")),
    ]
    if not unrestricted:
        contract.append({t: sorted(cpus) for t, cpus in affinity.items()})
    return {
        "id": attempt.split("/")[-1],
        "date": start["started_at"][:10],
        "new": new[1:],
        "old": old[1:],
        "cpu": meta["cpu"],
        "cores": env["cores"],
        "cpus": env["cpus"],
        "rounds": rounds,
        "placement": placement,
        "affinity": {t: sorted(c) for t, c in affinity.items()},
        "condition": json.dumps(contract, sort_keys=True),
        "samples": samples,
        "bytes": CORPORA["wikidata-x4"][2],
        "source": evidence,
        "commits": commits,
        "toolchain": files["toolchain.txt"].decode().splitlines()[0],
        "dispatch": files.get("dispatch.txt", b"").decode().strip(),
    }


def recorded() -> list[dict]:
    records = []
    attempts = {}
    archives = set()
    for source_path in sorted(RECORDS.glob("*/source.json")):
        source = json.loads(source_path.read_text())
        run = validate((source_path.parent / "evidence.tar.gz").read_bytes(), source)
        digest = run["source"]["sha256"]
        if run["id"] in attempts and attempts[run["id"]] != digest:
            raise ValueError(f"{run['id']}: conflicting archives for one attempt")
        if digest not in archives:
            records.append(run)
        archives.add(digest)
        attempts[run["id"]] = digest
    return sorted(
        records,
        key=lambda r: (version(r["new"]), r["placement"] == "Unrestricted", r["id"]),
        reverse=True,
    )


def ingest(ref: str) -> list[str]:
    receipt_root = f"receipts/{RECIPE}"
    invalid = []
    for attempt in git("ls-tree", "--name-only", f"{ref}:{receipt_root}").decode().splitlines():
        if not ATTEMPT.fullmatch(attempt):
            continue
        try:
            base = f"{ref}:{receipt_root}/{attempt}"
            start = json.loads(git("show", f"{base}/started.json"))
            tags = release_tags(start)
            if not tags:
                continue
            end = json.loads(git("show", f"{base}/ended.json"))
            evidence = json.loads(git("show", f"{base}/evidence.json"))
            commit, bundle = evidence["evidence_commit"], evidence["bundle"]
            require(
                SHA.fullmatch(commit) and BUNDLE.fullmatch(bundle), "invalid evidence reference"
            )
            git("merge-base", "--is-ancestor", commit, ref)
            archive = git("show", f"{commit}:{bundle}")
            sidecar = git("show", f"{commit}:{bundle}.sha256").decode().split()[0]
            source = {
                "started": start,
                "ended": end,
                "evidence": evidence,
                "commits": verify_pin(start, tags),
                "sidecar": sidecar,
            }
            run = validate(archive, source)
            require(run["id"] == attempt, "receipt directory does not match attempt")
            dest = RECORDS / attempt
            RECORDS.mkdir(parents=True, exist_ok=True)
            with tempfile.TemporaryDirectory(prefix=".record-", dir=RECORDS) as temp:
                pending = Path(temp) / attempt
                pending.mkdir()
                (pending / "source.json").write_text(
                    json.dumps(source, indent=2, sort_keys=True) + "\n"
                )
                (pending / "evidence.tar.gz").write_bytes(archive)
                try:
                    pending.rename(dest)
                except OSError:
                    if not dest.is_dir() or any(
                        (dest / p.name).read_bytes() != p.read_bytes() for p in pending.iterdir()
                    ):
                        raise ValueError("record already exists with conflicting content") from None
            print(f"{attempt}: {run['new']} vs {run['old']} ({run['placement']})")
        except (
            ValueError,
            TypeError,
            KeyError,
            IndexError,
            subprocess.CalledProcessError,
            tarfile.TarError,
        ) as exc:
            invalid.append(f"{attempt}: {exc}")
    return invalid


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--evidence-ref", default="origin/evidence")
    parser.add_argument("--require", metavar="RELEASE_TAG")
    args = parser.parse_args()
    if args.require and not TAG.fullmatch(args.require):
        parser.error("--require expects vMAJOR.MINOR.PATCH")
    for failure in ingest(args.evidence_ref):
        print(f"Skipped attempt: {failure}")
    if args.require and not any(
        r["new"] == args.require[1:]
        and r["placement"] == "Unrestricted"
        and {10, 20} <= r["samples"].keys()
        for r in recorded()
    ):
        parser.exit(1, f"No complete unrestricted ×4 History comparison for {args.require}\n")


if __name__ == "__main__":
    main()
