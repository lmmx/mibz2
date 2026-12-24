"""Skip heavy decoder CI only for a completely classified diff.

Every changed path falls into one scope:
- data: prose and frontier data; no heavy job reads it.
- frontier: the frontier's operational tooling and its dedicated tests. frontier.yml's
  check job runs their regression suites; no decoder, fuzz, wheel or Python package job
  imports them.
- workstation: the workstation queue and evidence submission; Test's submit job is their
  only CI consumer, so it alone runs.
- anything else (None): the full suite.
Data mixes with either tooling scope; frontier and workstation together, any unknown
path, an empty diff or an unavailable comparison select the full suite.

Use the complete Git diff, not the GitHub paths-filter 300-file list.
"""

import json
import os
import re
import subprocess
import sys


def lightweight(path):
    if path in {
        "AGENTS.md",
        "CLAUDE.md",
        "GEMINI.md",
        "docs/STEWARDSHIP.md",
        "docs/RELEASING.md",
        "frontier/config.toml",
        "frontier/limits.toml",
        "frontier/swarm.toml",
        "frontier/surface.tsv",
        "frontier/dead-ends.tsv",
        "frontier/ledger.tsv",
        "frontier/atlas/catalog.json",
        "frontier/model/receipt.json",
    }:
        return True
    if path.endswith(".md") and path.startswith(
        ("docs/journal/", "docs/notebook/", "docs/team/", "docs/site/", "frontier/")
    ):
        return True
    if path.startswith("frontier/editorial/") and path.endswith(".json"):
        return True
    return path.startswith(("frontier/claims/", "frontier/blog/")) and path.endswith(".toml")


# Each test's suite runs in frontier.yml's check job when frontier/tools/ changes.
FRONTIER_TESTS = {
    "tests/test_frontier.py",
    "tests/test_swarm.py",
    "tests/test_continuation.py",
    "tests/test_pressure_relief.py",
    "tests/test_model_pressure.py",
    "tests/test_permutation_atlas.py",
    "tests/test_editorial_pressure.py",
    "tests/test_convergence.py",
    "tests/test_release_scope.py",
    "tests/test_ledger.py",
    "tests/test_workstation_receipts.py",
    "tests/test_health.py",
}

# Read only by Test's submit job (and the workstation itself). bench.yml and
# bench-links.yml exclude the same paths from their bench/** triggers.
WORKSTATION = {
    "bench/run-queue.sh",
    "bench/await-submit.sh",
    "bench/run_requests.py",
    "bench/submit.sh",
    "bench/receipt.sh",
    "bench/workstation-queue.txt",
    "bench/test_workstation_queue.py",
    "bench/test_run_queue_multi.py",
    "bench/test_refusal_receipts.py",
    "bench/test_run_requests.py",
    "bench/test_submit.py",
    # the exploratory lane (frontier/OPERATIONS.md): its rule and reset, and their tests
    "bench/exploratory.py",
    "bench/test_exploratory.py",
    "bench/test_exploratory_lane.py",
    # the cooperative lifecycle (bench/cooperative/LIFECYCLE.md): its batch runner, the
    # measurement interface and their fixtures; plans and contract under bench/cooperative/
    "bench/cooperative.py",
    "bench/test_cooperative.py",
    "bench/cooperative_probe.py",
    "bench/coop_measure.py",
    "bench/test_coop_measure.py",
    "bench/test_cooperative_acceptance.py",
    "bench/cooperative/**",
    # the Podman housing (bench/podman/README.md): its launcher, image, tests and stand-in
    "bench/podman/**",
    "bench/test_podman_housing.py",
    "bench/test_podman_containment.py",
}


def scope(path):
    if lightweight(path):
        return "data"
    if re.fullmatch(r"frontier/tools/[^/]+\.py", path) or path in FRONTIER_TESTS:
        return "frontier"
    if path in WORKSTATION or any(
        w.endswith("/**") and path.startswith(w[:-2]) for w in WORKSTATION
    ):
        return "workstation"
    return None


def select(paths):
    """(full, submit): run the full suite, or else whether to run the submit job."""
    scopes = {scope(path) for path in paths} - {"data"}
    if not paths or None in scopes or len(scopes) > 1:
        return True, True
    return False, scopes == {"workstation"}


def full_suite(paths):
    return select(paths)[0]


def git(*args):
    return subprocess.run(["git", *args], capture_output=True, check=True).stdout


def merge_parent(head_sha):
    """The base side of the checked-out PR merge commit, or None.

    The payload's base.sha is the base tip when the event fired. GitHub can build
    the merge ref on a newer base, and then master's drift between the two counts
    as changed (#1017: 7 paths for a 1-file diff). The merge commit's first parent
    is the base CI actually tests on, so diff against it whenever HEAD is exactly
    (that parent, this PR's head).
    """
    parents = git("rev-list", "--parents", "-n", "1", "HEAD").decode().split()[1:]
    if len(parents) == 2 and parents[1] == head_sha:
        return parents[0]
    return None


def classify():
    event = os.environ.get("GITHUB_EVENT_NAME")
    if event not in ("pull_request", "push"):
        return True, True, "manual or other event"
    if os.environ.get("GITHUB_REF", "").startswith("refs/tags/"):
        return True, True, "release tag"
    with open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8") as file:
        payload = json.load(file)
    base = payload["pull_request"]["base"]["sha"] if event == "pull_request" else payload["before"]
    if event == "pull_request":
        base = merge_parent(payload["pull_request"]["head"]["sha"]) or base
    if not re.fullmatch(r"[0-9a-f]{40}", base) or base == "0" * 40:
        return True, True, "no usable base"
    try:
        git("cat-file", "-e", f"{base}^{{commit}}")
    except subprocess.CalledProcessError:
        git("fetch", "--no-tags", "--depth=1", "origin", base)
    # Compare the actual checked-out tree, including the PR merge result.
    # --no-renames counts both ends of a rename. NUL handles unusual filenames.
    raw = git("diff", "--name-only", "--no-renames", "--no-ext-diff", "-z", base, "HEAD")
    paths = [os.fsdecode(path) for path in raw.split(b"\0") if path]
    return (*select(paths), f"{len(paths)} changed paths")


def self_test():
    assert not full_suite(
        [
            "frontier/config.toml",
            "frontier/limits.toml",
            "frontier/swarm.toml",
            "frontier/flags/example.md",
        ]
    )
    assert not full_suite(
        [
            "docs/journal/entry.md",
            "docs/notebook/2026-11-30-note/README.md",
            "docs/site/blog/post.md",
        ]
    )
    assert not full_suite(
        [
            "frontier/claims/new.toml",
            "frontier/surface.tsv",
            "frontier/ledger.tsv",
        ]
    )
    assert not full_suite(
        [
            "frontier/editorial/12e149b06406ae5d60cf5718.json",
            "frontier/editorial/config.json",
            "frontier/atlas/catalog.json",
            "frontier/model/receipt.json",
        ]
    )
    for path in (
        "src/lib.rs",
        "tests/fixtures/induction-prose.txt",
        "Cargo.toml",
        "Cargo.lock",
        "pyproject.toml",
        "python/mibz2/__init__.py",
        "examples/probe.rs",
        "bench/recipe.sh",
        ".github/workflows/test.yml",
        ".github/ci_scope.py",
        ".github/coordination/coord.py",
        "frontier/tools/sub/x.py",
        "frontier/tools/run.sh",
        "tests/test_other.py",
        "bench/test_dose.py",
        "bench/bundle.sh",
        ".just/submit.just",
        "docs/scripts/build.py",
        "docs/journal/model.py",
        "docs/notebook/2026-11-30-note/verify.py",
        "docs/notebook/2026-11-30-note/mmapdrv.rs",
        "frontier/editorial/tool.py",
        "frontier/convergence/fixtures.json",
        "frontier/flux/replay-03c7dc.json",
        "unknown.file",
        "README.md",
        "CHANGELOG.md",
        "rust-toolchain.toml",
    ):
        assert full_suite(["docs/journal/entry.md", path]), path
    assert full_suite([f"docs/journal/{n}.md" for n in range(501)] + ["src/open.rs"])
    assert select([]) == (True, True)
    # #2254: frontier tooling, its dedicated test and prose; frontier.yml runs its suites.
    pr_2254 = [
        "frontier/EDITORIAL.md",
        "frontier/deltas/2026-12-02-pressure-convergence-refinement-editorial-seam.md",
        "frontier/tools/editorial_pressure.py",
        "tests/test_editorial_pressure.py",
    ]
    assert select(pr_2254) == (False, False)
    assert select(["frontier/tools/swarm.py", "tests/test_ledger.py"]) == (False, False)
    workstation = ["bench/run-queue.sh", "bench/test_workstation_queue.py", "docs/notebook/n.md"]
    assert select(workstation) == (False, True)
    assert select(["bench/workstation-queue.txt"]) == (False, True)
    cooperative = ["bench/coop_measure.py", "bench/test_cooperative.py", "bench/cooperative/x.json"]
    assert select(cooperative) == (False, True)
    assert select(["bench/cooperative/LIFECYCLE.md"]) == (False, True)
    assert select(["bench/cooperativeX.py"]) == (True, True)
    for extra in (
        "src/lib.rs",
        "Cargo.toml",
        "pyproject.toml",
        "python/mibz2/__init__.py",
        ".github/ci_scope.py",
        ".github/workflows/frontier.yml",
        ".github/workflows/test.yml",
        "frontier/convergence/fixtures.json",
        "bench/report.py",
        "unknown.file",
        "examples/ab.rs",
        "bench/coop_decoder.py",
    ):
        assert select(pr_2254 + [extra]) == (True, True), extra
        assert select(workstation + [extra]) == (True, True), extra
    # Two tooling scopes at once are mixed scope.
    assert select(pr_2254 + workstation) == (True, True)
    # The benchmark workflows ignore exactly the workstation paths.
    here = os.path.dirname(os.path.abspath(__file__))
    for name in ("bench.yml", "bench-links.yml"):
        with open(os.path.join(here, "workflows", name), encoding="utf-8") as file:
            ignored = set(re.findall(r'^\s*- "!(bench/[^"]+)"$', file.read(), re.M))
        assert ignored == WORKSTATION, (name, ignored ^ WORKSTATION)
    print("CI scope tests passed")


if __name__ == "__main__":
    if "--self-test" in sys.argv:
        self_test()
    else:
        try:
            full, submit, reason = classify()
        except (OSError, KeyError, ValueError, TypeError, subprocess.CalledProcessError) as exc:
            full, submit, reason = True, True, f"comparison unavailable ({type(exc).__name__})"
        print(f"full decoder suite: {full}; submit job: {submit}; {reason}")
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
            file.write(f"full={str(full).lower()}\nsubmit={str(submit).lower()}\n")
