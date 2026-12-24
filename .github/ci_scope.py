"""Skip heavy decoder CI only for a completely classified diff.

Every changed path falls into one scope:
- data: prose and frontier data; no heavy job reads it.
- frontier: the frontier's operational tooling and its dedicated tests, and the release
  chain's declaration (RELEASE_DECLARATION). frontier.yml's
  check job runs their regression suites; no decoder, fuzz, wheel or Python package job
  imports them.
- workstation: the workstation queue and evidence submission; Test's submit job is their
  only CI consumer, so it alone runs.
- research: an artifact under research/ that no job here reads. Workflows with their own
  triggers are not affected: AB recipe validation, frontier, attribution, site and Lean docs.
- anything else (None): the full suite. That includes a research path that the decoder build
  or its tests read (RESEARCH_BUILD_INPUTS), a manifest that would cut them out of the package
  (PACKAGE_BOUNDARIES), a .gitattributes (it changes how git writes the files below it), or one
  that a live queue row's validator can read, directly or through the code it runs
  (live_recipe_inputs), unless recipe validation refuses a run that reads it (unread_inputs).
Data mixes with any one scope; two scopes together, any unknown path, an empty diff or an
unavailable comparison select the full suite.

Use the complete Git diff, not the GitHub paths-filter 300-file list.
"""
import contextlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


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
    return (
        path.startswith(("frontier/claims/", "frontier/blog/"))
        and path.endswith(".toml")
    )


# Read by the release chain alone (run-signal.yml), whose suite runs in frontier.yml's check job when
# it changes. bench.yml and bench-links.yml exclude it from their bench/** triggers.
RELEASE_DECLARATION = "bench/release-chain.toml"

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


# The only research paths the heavy jobs read. self_test() scans their sources for others.
RESEARCH_BUILD_INPUTS = {
    # compiled into examples/ab.rs by #[path], and packaged in the crate (Cargo.toml)
    "research/composition-probes/cycle-tape-emitter-i9/src",
    # decoded by a test in src/open.rs
    "research/composition-probes/a6b-aos6fp-ship-i9/corpora",
}
# Cargo packages no file below a nested Cargo.toml, so one in any folder above those inputs drops
# them from the crate and the sdist, which no job on the light path would notice.
PACKAGE_BOUNDARIES = {
    f"{'/'.join(root.split('/')[:depth])}/Cargo.toml"
    for root in RESEARCH_BUILD_INPUTS for depth in range(1, root.count("/") + 1)
}
RESEARCH_PATH = re.compile(r"\bresearch/[A-Za-z0-9_./-]*[A-Za-z0-9_-]")


def within(path, roots):
    return any(path == root or path.startswith(root + "/") for root in roots)


CODE = (".py", ".sh", ".rs", ".toml", ".just")
# How code names a path: research/x/y, ../y, "research" / "x" / "y" or "research", "x", "y"
NAMED = (r"(research|\.\.)/[A-Za-z0-9_./-]+"
         r"""|["']research["']( *[/,] *["'][A-Za-z0-9_./-]+["'])+""")


def committed(ref, *paths, cwd=ROOT):
    """The files at `ref` under `paths`. Raises when git cannot say."""
    listing = subprocess.run(
        ["git", "ls-tree", "-r", "-z", "--name-only", ref, "--", *paths],
        cwd=cwd, capture_output=True, text=True, check=True,
    ).stdout
    return [path for path in listing.split("\0") if path]


def follow_references(ref, roots, cwd=ROOT):
    """`roots`, and every research path that code in them names, and so on.

    A driver can import a planner or copy a sibling's source, so a recipe's inputs do not end at
    its own directory. Whole paths (research/x/y) and relative ones (../y) both count, comments
    included. A name counts when a file or directory at `ref` has it.
    """
    files = set(committed(ref, "research", cwd=cwd))
    folders = {parent for path in files for parent in parents(path)}
    roots, todo = set(roots), list(roots)
    while todo:
        root = todo.pop()
        code = [path for path in files if within(path, {root}) and path.endswith(CODE)]
        if not code:
            continue
        found = subprocess.run(
            ["git", "grep", "-I", "-o", "-z", "-E", NAMED, ref, "--", *code],
            cwd=cwd, capture_output=True, text=True,
        )
        if found.returncode not in (0, 1) or found.stderr:
            raise ValueError(found.stderr.strip())
        for line in found.stdout.splitlines():
            source, name = line.removeprefix(f"{ref}:").split("\0")
            name = re.sub(r"[\"'] *[/,] *[\"']", "/", name).strip("\"'")
            if name.startswith("../"):
                name = os.path.normpath(os.path.join(os.path.dirname(source), name))
            name = name.rstrip("./")
            if name in files and name.count("/") > 1:
                name = os.path.dirname(name)
            if name.count("/") and (name in files or name in folders) and not within(name, roots):
                roots.add(name)
                todo.append(name)
    return roots


def parents(path):
    while path := os.path.dirname(path):
        yield path


@contextlib.contextmanager
def every_read_checked(reader):
    """`reader` (bench/ab_recipe_ci.py) takes some failed reads as "nothing there". While this
    lasts, each git command it runs raises unless git answered: 0, or 1 for a search that found
    nothing, and no complaint either way."""
    real = reader._git

    def checked(cwd, *args):
        result = real(cwd, *args)
        if result.stderr or result.returncode > 1:
            raise ValueError(f"git {' '.join(args[:2])}: {result.stderr.strip()}")
        return result

    reader._git = checked
    try:
        yield
    finally:
        reader._git = real


def live_recipe_inputs(ref, cwd=ROOT):
    """Research paths that the validators of the recipes with a live queue row at `ref` can read.

    The recipes and their declared inputs come from bench/ab_recipe_ci.py, which keys AB recipe
    validation on them. To those are added the files named in the validator's definition or in the
    recipe's plan, each with its directory, and whatever the code in all of them names in turn.
    A directory is named more often than each file in it is read: the paths that the inputs file
    lists as `unread` are left out (unread_inputs).
    Raises when any of it cannot be read, so that the caller runs everything.
    """
    sys.path.insert(0, os.path.join(ROOT, "bench"))
    import ab_recipe_ci

    with every_read_checked(ab_recipe_ci):
        return _live_recipe_inputs(ab_recipe_ci, ref, cwd)


def unread_inputs(refs, cwd=ROOT):
    """The files that the validation key's inputs file says no live validator reads, at every ref.

    AB recipe validation refuses a run that touches one (ab_recipe_ci.py, _unread_touches), unless
    the recipe's key hashes it by name: then it is that recipe's input, and is not left out."""
    sys.path.insert(0, os.path.join(ROOT, "bench"))
    import ab_recipe_ci

    unread = None
    with every_read_checked(ab_recipe_ci):
        for ref in refs:
            spec = ab_recipe_ci.inputs_spec(cwd, ref)
            declared = {path.rstrip("/") for path in spec["shared"]}
            for name in ab_recipe_ci.live_validators(cwd, ref):
                entry = spec["recipes"].get(name) or ab_recipe_ci.static_entry(cwd, ref, name)
                declared |= {path.rstrip("/") for path in entry["paths"]}
            here = {u for u in spec.get("unread", ()) if not within(u, declared)
                    and not any(within(d, {u}) for d in declared)}
            unread = here if unread is None else unread & here
    return unread


def _live_recipe_inputs(ab_recipe_ci, ref, cwd):
    # a search passes over a file that is missing, so ask for each one they depend on first
    needed = committed(ref, ab_recipe_ci.QUEUE, ab_recipe_ci.INPUTS, *ab_recipe_ci.JUSTFILES, cwd=cwd)
    if ab_recipe_ci.QUEUE not in needed:
        raise ValueError(f"no {ab_recipe_ci.QUEUE} at {ref}")
    for path in needed:
        subprocess.run(["git", "show", f"{ref}:{path}"], cwd=cwd, capture_output=True, check=True)
    spec = ab_recipe_ci.inputs_spec(cwd, ref)
    found = {path.rstrip("/") for path in spec["shared"]}
    for name in ab_recipe_ci.live_validators(cwd, ref):
        entry = spec["recipes"].get(name) or ab_recipe_ci.static_entry(cwd, ref, name)
        found |= {path.rstrip("/") for path in entry["paths"]}
        text = ab_recipe_ci._definition_closure(cwd, ref, name)
        for plan in committed(ref, f"bench/cooperative/{name}.json", cwd=cwd):
            text.append(subprocess.run(
                ["git", "show", f"{ref}:{plan}"], cwd=cwd, capture_output=True, text=True, check=True,
            ).stdout)
        for path in RESEARCH_PATH.findall("\n".join(text)):
            folder = os.path.dirname(path)
            is_file = "." in os.path.basename(path)
            found.add(folder if is_file and folder != "research" else path)
    return follow_references(ref, {path for path in found if path.startswith("research/")}, cwd)


def scope(path, live=(), unread=()):
    if path.startswith("research/"):
        heavy = (path in PACKAGE_BOUNDARIES or os.path.basename(path) == ".gitattributes"
                 or within(path, RESEARCH_BUILD_INPUTS)
                 or (within(path, live) and not within(path, unread)))
        return None if heavy else "research"
    if lightweight(path):
        return "data"
    if re.fullmatch(r"frontier/tools/[^/]+\.py", path) or path in FRONTIER_TESTS or path == RELEASE_DECLARATION:
        return "frontier"
    if path in WORKSTATION or any(
        w.endswith("/**") and path.startswith(w[:-2]) for w in WORKSTATION
    ):
        return "workstation"
    return None


def select(paths, live=(), unread=()):
    """(full, submit): run the full suite, or else whether to run the submit job."""
    scopes = {scope(path, live, unread) for path in paths} - {"data"}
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
    live, unread = set(), set()
    if any(path.startswith("research/") for path in paths) and not select(paths)[0]:
        try:
            # both sides: a deleted or moved directory is only found where it still exists
            live = live_recipe_inputs(base, os.getcwd()) | live_recipe_inputs("HEAD", os.getcwd())
            unread = unread_inputs((base, "HEAD"), os.getcwd())
        except Exception as exc:  # any failure to read them must not skip a job
            return True, True, f"live recipe inputs unavailable ({type(exc).__name__})"
    return (*select(paths, live, unread), f"{len(paths)} changed paths")


def heavy_job_research_reads():
    """Existing research paths named in code the heavy jobs build or run, comments aside."""
    with open(os.path.join(ROOT, ".github/workflows/test.yml"), encoding="utf-8") as file:
        scripts = set(re.findall(r"\bbench/[A-Za-z0-9_/.-]+\.(?:py|sh)\b", file.read()))
    todo = sorted(scripts)
    while todo:  # and the bench modules they import
        script = os.path.join(ROOT, todo.pop())
        if not os.path.exists(script):
            continue
        with open(script, encoding="utf-8") as file:
            names = re.findall(r"^\s*(?:import|from) +([A-Za-z0-9_]+)", file.read(), re.M)
        for module in (f"bench/{name}.py" for name in names):
            if module not in scripts and os.path.exists(os.path.join(ROOT, module)):
                scripts.add(module)
                todo.append(module)
    listed = subprocess.run(
        ["git", "ls-files", "--", "src", "examples", "benches", "tests/*.rs", "tests/common",
         "build.rs", "Cargo.toml", "python", "bench/moonshot"],
        cwd=ROOT, capture_output=True, text=True, check=True,
    ).stdout.split()
    reads = {}
    for path in {*listed, *scripts}:
        if not path.endswith((".rs", ".py", ".sh", ".toml")) or not os.path.exists(os.path.join(ROOT, path)):
            continue
        with open(os.path.join(ROOT, path), encoding="utf-8") as file:
            for line in file:
                if line.lstrip().startswith(("//", "#!", "# ")):
                    continue
                for found in RESEARCH_PATH.findall(line):
                    if os.path.exists(os.path.join(ROOT, found)):
                        reads.setdefault(found, path)
    return reads


def self_test_research():
    notes = ["frontier/deltas/x.md", "frontier/dead-ends.tsv", "docs/journal/x.md"]
    probe = [
        "research/explorations/x/README.md", "research/explorations/x/probe.rs",
        "research/explorations/x/Cargo.toml", "research/explorations/x/results/raw.jsonl",
        "research/lean-bwt/LeanBwt/New.lean", "research/cost-map/results/x.json",
    ]
    live = {"research/recipes/live"}
    assert select(probe + notes, live) == (False, False)
    assert select(["research/recipes/live-not/x.py"], live) == (False, False)
    # #4000: a file in a directory that a live recipe names, which validation says none reads
    unread = {"research/recipes/live/page.json", "bench/release-scaling"}
    assert select(["research/recipes/live/page.json"] + notes, live, unread) == (False, False)
    assert select(["research/recipes/live/page.json"], live) == (True, True)
    for path in ("research/recipes/live/page.json.py", "research/recipes/live/x/page.json",
                 "bench/release-scaling/x/meta.json"):  # tests read these: no scope of their own
        assert select(["research/recipes/live/page.json", path], live, unread) == (True, True), path
    for path in RESEARCH_BUILD_INPUTS:  # the list cannot hide what the decoder build reads
        assert select([path + "/x"], live, unread | {path}) == (True, True), path
    for path in (
        "research/recipes/live/score.py",  # a live recipe's input
        "research/composition-probes/cycle-tape-emitter-i9/src/emitters.rs",  # built by examples/ab.rs
        "research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2",  # read by a src/ test
        # an eol rule above that corpus corrupts it on checkout, and git reads one at any depth
        "research/.gitattributes", "research/composition-probes/.gitattributes",
        "src/open.rs", "Cargo.toml", "Cargo.lock", "Justfile", ".just/x.just", "examples/ab.rs",
        "tests/decode.rs", "tests/fixtures/x.bz2", "pyproject.toml", "rust-toolchain.toml",
        ".github/ci_scope.py", ".github/workflows/test.yml", "bench/recipe.sh", "CHANGELOG.md",
        "bench/workstation-queue.txt", "bench/cooperative/x.json", "frontier/tools/frontier.py",
        "docs/scripts/render_stages.py", "researcher/x.md", "unknown.file",
    ):
        assert select(probe + notes + [path], live) == (True, True), path
    for path in RESEARCH_BUILD_INPUTS:
        assert os.path.exists(os.path.join(ROOT, path)), path
    reads = heavy_job_research_reads()
    assert any("cycle-tape-emitter-i9" in path for path in reads), "the scan finds nothing"
    missed = {path: by for path, by in reads.items() if not within(path, RESEARCH_BUILD_INPUTS)}
    assert not missed, f"add to RESEARCH_BUILD_INPUTS: {missed}"


@contextlib.contextmanager
def failing_show(path, after=0):
    """`git show REF:path` fails as an unreadable object does, once it has worked `after` times;
    every other command runs. Yields the list of the reads seen."""
    real, seen = subprocess.run, []

    def run(argv, *args, **kwargs):
        if argv[:2] == ["git", "show"] and argv[2].endswith(":" + path):
            seen.append(argv)
        if seen and seen[-1] is argv and len(seen) > after:
            if kwargs.get("check"):
                raise subprocess.CalledProcessError(128, argv)
            return subprocess.CompletedProcess(argv, 128, "", "unreadable")
        return real(argv, *args, **kwargs)

    subprocess.run = run
    try:
        yield seen
    finally:
        subprocess.run = real


def self_test_package():
    """What a nested manifest does to the crate's file list, by cargo itself where it is installed."""
    root = "research/composition-probes/cycle-tape-emitter-i9/src"
    above = [f"{folder}/Cargo.toml" for folder in parents(root)]
    assert len(above) == 3 and set(above) <= PACKAGE_BOUNDARIES
    for path in above:
        assert select([path, "docs/journal/x.md"]) == (True, True), path
        assert not os.path.exists(os.path.join(ROOT, path)), f"{path} hides {root} from the crate"
    # manifests beside or below other artifacts, and other files above the packaged source
    for path in ("research/composition-probes/other/Cargo.toml", "research/explorations/Cargo.toml",
                 "research/composition-probes/cycle-tape-emitter-i9/probe/Cargo.toml",
                 "research/composition-probes/cycle-tape-emitter-i9/README.md"):
        assert select([path]) == (False, False), path
    if not shutil.which("cargo"):
        return
    with open(os.path.join(ROOT, "Cargo.toml"), encoding="utf-8") as file:
        exclude = re.search(r"^exclude = \[.*?^\]", file.read(), re.M | re.S).group()

    def packaged(extra):
        with tempfile.TemporaryDirectory() as crate:
            manifest = '[package]\nname = "x"\nversion = "0.1.0"\nedition = "2021"\n'
            for name, text in {"Cargo.toml": manifest + exclude, "src/lib.rs": "",
                               f"{root}/emitters.rs": "", **{path: manifest for path in extra}}.items():
                os.makedirs(os.path.dirname(os.path.join(crate, name)), exist_ok=True)
                with open(os.path.join(crate, name), "w", encoding="utf-8") as file:
                    file.write(text)
            # cargo lists a repository's files, as in a release, from its index
            for step in (["init", "-q"], ["add", "-A"]):
                subprocess.run(["git", *step], cwd=crate, check=True)
            return subprocess.run(["cargo", "package", "--list", "--offline", "--allow-dirty"],
                                  cwd=crate, capture_output=True, text=True, check=True).stdout.splitlines()

    assert f"{root}/emitters.rs" in packaged([])
    assert f"{root}/emitters.rs" in packaged(["research/composition-probes/other/Cargo.toml"])
    for path in above:
        assert f"{root}/emitters.rs" not in packaged([path]), f"{path} no longer needs the full suite"


def self_test_events():
    """classify() on real merges in a scratch repository, with this repository's own reader."""
    queue, just = "bench/workstation-queue.txt", ".just/r.just"
    row = "bench-r    some/branch    expect=1m    text\n"
    row_d = "bench-d    some/branch    expect=1m    text\n"
    recipe = (
        "bench-r:\n    true\n\nvalidate-bench-r:\n    python3 research/r/validate.py\n"
        "    cat research/corpus/a.txt research/top.txt\n"
        "\nvalidate-bench-d:\n    true\n"
    )
    with tempfile.TemporaryDirectory() as repo:
        def run(*args):
            return subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args],
                cwd=repo, capture_output=True, text=True, check=True,
            ).stdout.strip()

        def commit(files):
            for name, text in files.items():
                path = os.path.join(repo, name)
                os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
                if text is None:
                    os.remove(path)
                    continue
                with open(path, "w", encoding="utf-8") as file:
                    file.write(text)
            run("add", "-A")
            run("commit", "-q", "--allow-empty", "-m", "x")
            return run("rev-parse", "HEAD")

        def outcome(base, files, event="pull_request", ref="refs/pull/1/merge"):
            """(full, submit) for a change on top of `base`, merged as GitHub tests it."""
            run("checkout", "-q", "--detach", base)
            head = commit(files)
            assert run("diff", "--name-only", base, head), "the case changes nothing"
            payload = {"before": base}
            if event == "pull_request":
                run("checkout", "-q", "--detach", base)
                run("merge", "-q", "--no-ff", "-m", "merge", head)
                payload = {"pull_request": {"base": {"sha": base}, "head": {"sha": head}}}
            with open(os.path.join(repo, ".git/event.json"), "w", encoding="utf-8") as file:
                json.dump(payload, file)
            env = {**os.environ, "GITHUB_EVENT_NAME": event, "GITHUB_REF": ref,
                   "GITHUB_EVENT_PATH": os.path.join(repo, ".git/event.json"),
                   "GITHUB_OUTPUT": os.path.join(repo, ".git/out")}
            open(env["GITHUB_OUTPUT"], "w").close()
            subprocess.run([sys.executable, os.path.abspath(__file__)], cwd=repo, env=env,
                           capture_output=True, check=True)
            with open(env["GITHUB_OUTPUT"], encoding="utf-8") as file:
                out = dict(line.strip().split("=") for line in file)
            return out["full"] == "true", out["submit"] == "true"

        full, light = (True, True), (False, False)
        run("init", "-q")
        # bench-r's inputs are read from its own text; bench-d's are only declared
        def inputs(unread, paths=("research/declared",)):
            return json.dumps({"version": 1, "shared": ["research/shared/s.txt"], "unread": unread, "recipes": {
                "bench-d": {"paths": list(paths), "builds": False}}})

        page = "research/plan/results/page.json"
        spec = inputs([page, "research/r/hashed.json", "research/declared/y.txt", "research/shared"])
        base = commit({queue: row + row_d, "Justfile": "import '.just/r.just'\n", just: recipe,
                       "bench/ab-validation-inputs.json": spec, "src/lib.rs": "\n",
                       "bench/cooperative/bench-r.json": '{"child": "research/planned/child.sh"}\n',
                       # the driver imports a planner, which reads its results and a sibling
                       "research/r/validate.py": "sys.path.insert(0, 'research/plan')\n",
                       "research/plan/plan.py": "open('../sib/clock.rs')\n"
                                         "ROOT / 'research' / 'split' / 'x.rs'\n",
                       "research/split/x.rs": "\n",
                       "research/plan/results/prices.json": "{}\n", "research/sib/clock.rs": "\n",
                       page: "{}\n",
                       "research/shared/s.txt": "\n", "research/r/data.txt": "\n",
                       "research/other/x.rs": "\n"})
        pure = {"research/other/x.rs": "// new\n", "research/new/README.md": "x\n",
                "docs/journal/x.md": "x\n", "frontier/deltas/x.md": "x\n"}
        master = {"event": "push", "ref": "refs/heads/master"}
        assert outcome(base, pure) == light
        assert outcome(base, pure, **master) == light
        # a live recipe's input, edited or deleted, alone or among research files
        assert outcome(base, {"research/r/data.txt": "changed\n"}) == full
        assert outcome(base, {"research/r/data.txt": None}) == full
        assert outcome(base, {**pure, "research/r/validate.py": "pass\n"}) == full
        # one that only the recipe's text or its plan names: with its directory, or itself alone
        for path in ("research/corpus/b.txt", "research/top.txt", "research/planned/child.rs",
                     "research/declared/x.txt"):
            assert outcome(base, {path: "changed\n"}) == full, path
        assert outcome(base, {"research/top2.txt": "x\n"}) == light
        # one that is only reached through the driver's code, or that every recipe shares
        for path in ("research/plan/plan.py", "research/plan/results/prices.json",
                     "research/sib/clock.rs", "research/split/x.rs", "research/shared/s.txt"):
            assert outcome(base, {path: "changed\n"}) == full, path
        # one beside them that validation refuses a run for reading: alone, among notes or deleted
        assert outcome(base, {page: "changed\n"}) == light
        assert outcome(base, {**pure, page: None}) == light
        assert outcome(base, {page: "changed\n", "research/plan/results/prices.json": "[]\n"}) == full
        # but not one that a recipe's key hashes by name, whatever the list says
        for path in ("research/r/hashed.json", "research/declared/y.txt", "research/shared/s.txt"):
            assert outcome(base, {path: "changed\n"}) == full, path
        # nor one that only this change lists, or that it stops listing
        run("checkout", "-q", "--detach", base)
        unlisted = commit({"bench/ab-validation-inputs.json": inputs([])})
        assert outcome(unlisted, {page: "changed\n"}) == full
        assert outcome(unlisted, {page: "changed\n", "bench/ab-validation-inputs.json": spec}) == full
        assert outcome(base, {page: "changed\n", "bench/ab-validation-inputs.json": inputs([])}) == full
        # a whole directory of them, deleted or moved
        gone = {"research/plan/plan.py": None, "research/plan/results/prices.json": None}
        assert outcome(base, gone) == full
        moved = {**gone, "research/planner/plan.py": "open('../sib/clock.rs')\n"}
        assert outcome(base, moved) == full
        # a manifest above the packaged source: added, then deleted or moved away
        nested = "research/composition-probes/cycle-tape-emitter-i9/Cargo.toml"
        assert outcome(base, {nested: "[package]\n"}) == full
        run("checkout", "-q", "--detach", base)
        hidden = commit({nested: "[package]\n"})
        assert outcome(hidden, {nested: None}) == full
        assert outcome(hidden, {nested: None, "research/other/Cargo.toml": "[package]\n"}) == full
        # a rule for how git writes the files below it: added, then deleted
        rules = "research/.gitattributes"
        assert outcome(base, {rules: "*.bz2 text eol=crlf\n"}) == full
        run("checkout", "-q", "--detach", base)
        assert outcome(commit({rules: "*.bz2 text eol=crlf\n"}), {rules: None}) == full
        # mixed with production source, or with the queue
        assert outcome(base, {**pure, "src/lib.rs": "// x\n"}) == full
        assert outcome(base, {**pure, queue: "# " + row + row_d}) == full
        # release refs and manual runs never take the light path
        for ref in ("refs/tags/v0.5.36", "refs/tags/py-0.5.36"):
            assert outcome(base, pure, "push", ref) == full, ref
        assert outcome(base, pure, "workflow_dispatch", "refs/heads/master") == full
        # a retired row frees its directory; unreadable recipe inputs select everything
        run("checkout", "-q", "--detach", base)
        retired = commit({queue: "# " + row + row_d})
        assert outcome(retired, {"research/r/data.txt": "changed\n"}) == light
        run("checkout", "-q", "--detach", base)
        broken = commit({"bench/ab-validation-inputs.json": "{"})
        assert outcome(broken, pure) == full
        run("checkout", "-q", "--detach", base)
        assert outcome(commit({queue: None}), pure) == full, "no queue is not an empty queue"
        # each file the live inputs depend on, listed but unreadable
        run("checkout", "-q", "--detach", base)
        assert "research/plan" in live_recipe_inputs("HEAD", repo)
        for unreadable in (queue, just, "Justfile", "bench/ab-validation-inputs.json",
                           "bench/cooperative/bench-r.json"):
            with failing_show(unreadable, after=10**6) as seen:
                live_recipe_inputs("HEAD", repo)
            assert seen, unreadable
            # whichever of its reads is the one that fails
            for after in range(len(seen)):
                try:
                    with failing_show(unreadable, after):
                        live_recipe_inputs("HEAD", repo)
                except (ValueError, subprocess.CalledProcessError):
                    continue
                raise AssertionError(f"{unreadable}, unreadable after {after} reads, was taken as empty")


def self_test():
    assert not full_suite([
        "frontier/config.toml", "frontier/limits.toml",
        "frontier/swarm.toml", "frontier/flags/example.md",
    ])
    assert not full_suite([
        "docs/journal/entry.md",
        "docs/notebook/2026-11-30-note/README.md",
        "docs/site/blog/post.md",
    ])
    assert not full_suite([
        "frontier/claims/new.toml", "frontier/surface.tsv", "frontier/ledger.tsv",
    ])
    assert not full_suite([
        "frontier/editorial/12e149b06406ae5d60cf5718.json",
        "frontier/editorial/config.json",
        "frontier/atlas/catalog.json",
        "frontier/model/receipt.json",
    ])
    for path in (
        "src/lib.rs", "tests/fixtures/induction-prose.txt", "Cargo.toml",
        "Cargo.lock", "pyproject.toml", "python/mibz2/__init__.py",
        "examples/probe.rs", "bench/recipe.sh", ".github/workflows/test.yml",
        ".github/ci_scope.py", ".github/coordination/coord.py",
        "frontier/tools/sub/x.py", "frontier/tools/run.sh",
        "tests/test_other.py", "bench/test_dose.py", "bench/bundle.sh",
        ".just/submit.just",
        "docs/scripts/build.py", "docs/journal/model.py",
        "docs/notebook/2026-11-30-note/verify.py",
        "docs/notebook/2026-11-30-note/mmapdrv.rs",
        "frontier/editorial/tool.py",
        "frontier/convergence/fixtures.json",
        "frontier/flux/replay-03c7dc.json",
        "unknown.file",
        "README.md", "CHANGELOG.md", "rust-toolchain.toml",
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
    # #3999: arming a release. Its reader, its suite or anything else beside it is another matter.
    assert select([RELEASE_DECLARATION]) == (False, False)
    assert select([RELEASE_DECLARATION, "frontier/claims/release.toml", "docs/journal/x.md"]) == (False, False)
    for path in ("bench/release_chain.py", "bench/test_release_chain.py", "bench/release_inputs.py",
                 "bench/release-chain.toml.py", "bench/sub/release-chain.toml", "bench/workstation-queue.txt",
                 "Cargo.toml", "CHANGELOG.md"):
        assert select([RELEASE_DECLARATION, path]) == (True, True), path
    with open(os.path.join(ROOT, ".github/workflows/frontier.yml"), encoding="utf-8") as file:
        gate = re.search(r"if ! git diff --quiet [^\n]* -- ([^;\n]*); then\n(?:(?! +fi\n).*\n)*? +python3 bench/test_release_chain\.py\n",
                         file.read())
    assert gate and RELEASE_DECLARATION in gate.group(1).split(), "frontier.yml runs its suite"
    readers = subprocess.run(["git", "grep", "-lF", "release-chain.toml", "--", "src", "examples", "benches",
                              "tests", "python", "bench", ".just", "Justfile", "Cargo.toml", "pyproject.toml",
                              ".github/workflows/test.yml", ".github/workflows/CI.yml"],
                             cwd=ROOT, capture_output=True, text=True).stdout.split()
    assert set(readers) <= {"bench/release_chain.py", "bench/test_release_chain.py", "bench/ab-validation-inputs.json",
                            "bench/test_ab_validation_keys.py"}, readers
    workstation = ["bench/run-queue.sh", "bench/test_workstation_queue.py", "docs/notebook/n.md"]
    assert select(workstation) == (False, True)
    assert select(["bench/workstation-queue.txt"]) == (False, True)
    cooperative = ["bench/coop_measure.py", "bench/test_cooperative.py", "bench/cooperative/x.json"]
    assert select(cooperative) == (False, True)
    assert select(["bench/cooperative/LIFECYCLE.md"]) == (False, True)
    assert select(["bench/cooperativeX.py"]) == (True, True)
    for extra in (
        "src/lib.rs", "Cargo.toml", "pyproject.toml", "python/mibz2/__init__.py",
        ".github/ci_scope.py", ".github/workflows/frontier.yml", ".github/workflows/test.yml",
        "frontier/convergence/fixtures.json", "bench/report.py", "unknown.file",
        "examples/ab.rs", "bench/coop_decoder.py",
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
        expected = WORKSTATION | {RELEASE_DECLARATION}
        assert ignored == expected, (name, ignored ^ expected)
    self_test_research()
    self_test_package()
    self_test_events()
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
