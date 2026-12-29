"""Discover compiled-harness dry runs from the recipe definitions at a pinned commit."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


CHECK = "ab-recipe-validation"
VALIDATOR = r"^validate-(bench-[a-z0-9-]+)((?: [A-Za-z_][A-Za-z0-9_-]*)*):"
GIT_VALIDATOR = r"^validate-bench-[a-z0-9-]+( [A-Za-z_][A-Za-z0-9_-]*)*:"
QUEUE = "bench/workstation-queue.txt"
JUSTFILES = ("Justfile", ".just")
# Content-addressed validation (frontier/OPERATIONS.md, "Recipe validation: keys, reuse and the
# daily check"). A recipe's key hashes everything its validator reads; a passed key is stored on
# the STORE branch and a commit whose recipe has a stored key is not revalidated. The manifest of
# a commit (manifests/<sha>.json there) is what a ready signal and the workstation's admission
# read, and both recompute the key from the pin's git objects before trusting it.
INPUTS = "bench/ab-validation-inputs.json"
STORE = "ab-validation"
KEY_VERSION = 1
# What a validator that builds compiles, hashed whole whenever it builds (err towards too much).
BUILD_INPUTS = ("src", "benches", "examples", "tests", "Cargo.toml", "Cargo.lock", "build.rs",
                "rust-toolchain.toml")
# Existing recipe definitions, including the release drivers which accept historical
# harnesses. Carry these exact definitions forward until their plans change.
LEGACY_RECIPES = "4d9f74d8508caa282f78a20bf35868e036936a99"


def _git(cwd, *args):
    return subprocess.run(["git", *args], cwd=cwd, capture_output=True, text=True)


def _just_definitions(cwd, pin, recipe):
    header = rf"^{re.escape(recipe)}[ :]"
    files = _git(cwd, "grep", "-l", "-E", header, pin, "--", *JUSTFILES)
    if files.returncode not in (0, 1):
        raise ValueError(f"cannot locate {recipe} at {pin}: {files.stderr.strip()}")
    definitions = []
    for path in files.stdout.splitlines():
        source = _git(cwd, "show", path)
        if source.returncode:
            raise ValueError(f"cannot read {path}: {source.stderr.strip()}")
        definitions.extend(
            re.findall(
                rf"{header}[^\n]*\n(?:[ \t][^\n]*(?:\n|$)|\n)*",
                source.stdout,
                re.MULTILINE,
            )
        )
    return definitions


def _legacy_pin(cwd):
    if _git(cwd, "cat-file", "-e", f"{LEGACY_RECIPES}^{{commit}}").returncode:
        subprocess.run(
            ["git", "fetch", "-q", "--no-tags", "origin", LEGACY_RECIPES],
            cwd=cwd,
            capture_output=True,
            timeout=30,
            check=True,
        )
    return LEGACY_RECIPES


def _requires_declaration(cwd, pin, recipe):
    if _git(cwd, "cat-file", "-e", f"{pin}:bench/ab_recipe_ci.py").returncode:
        return False
    plan_path = f"bench/cooperative/{recipe}.json"
    plan = _git(cwd, "show", f"{pin}:{plan_path}")
    if plan.returncode == 0 and isinstance(json.loads(plan.stdout).get("measure"), dict):
        prior = _git(cwd, "show", f"{_legacy_pin(cwd)}:{plan_path}")
        return plan.stdout != prior.stdout
    definitions = _just_definitions(cwd, pin, recipe)
    for definition in definitions:
        body = definition.replace("\\\n", " ")
        # The direct Just recipes name the ab executable or its AB variable.
        # Delegated drivers can declare their own validation recipe.
        if re.search(r"\bab\b", body, re.IGNORECASE) and re.search(
            r"\brun\b[^\n]*\s--arms\b", body
        ):
            return definitions != _just_definitions(cwd, _legacy_pin(cwd), recipe)
    return False


def recipes(cwd, pin):
    """Only inspect the pin's Justfiles. The admission readers never execute them."""
    result = _git(cwd, "grep", "-h", "-E", GIT_VALIDATOR, pin, "--", *JUSTFILES)
    if result.returncode not in (0, 1):
        raise ValueError(
            f"cannot read benchmark dry-run definitions at {pin}: {result.stderr.strip()}"
        )
    return sorted({name for name, _ in re.findall(VALIDATOR, result.stdout, re.MULTILINE)})


def parameterised(cwd, pin):
    """Validators that take the queue's arguments: {recipe: number of parameters}."""
    result = _git(cwd, "grep", "-h", "-E", GIT_VALIDATOR, pin, "--", *JUSTFILES)
    if result.returncode not in (0, 1):
        raise ValueError(f"cannot read benchmark dry-run definitions at {pin}: {result.stderr.strip()}")
    found = re.findall(VALIDATOR, result.stdout, re.MULTILINE)
    return {name: len(params.split()) for name, params in found if params.strip()}


def queue_args(cwd, pin, recipe):
    """The `args=` of every queue row of the recipe at the pin, each as a list."""
    queue = _git(cwd, "show", f"{pin}:{QUEUE}")
    if queue.returncode:
        raise ValueError(f"cannot read {QUEUE} at {pin}: {queue.stderr.strip()}")
    rows = []
    for line in queue.stdout.splitlines():
        fields = line.split()
        if len(fields) < 2 or fields[0] != recipe or line.lstrip().startswith("#"):
            continue
        given = [f[5:] for f in fields[2:5] if f.startswith("args=")]
        if given and given[0]:
            rows.append(given[0].split(","))
    return rows


def refusal(cwd, pin, recipe, args, read_checks, read_manifest=None):
    """Return the mechanical reason a compiled-harness recipe cannot be admitted."""
    if not re.fullmatch(r"bench-[a-z0-9-]+", recipe):
        return None
    if recipe not in recipes(cwd, pin):
        if _requires_declaration(cwd, pin, recipe):
            return f"{recipe} at {pin[:12]} needs validate-{recipe} for its compiled A/B plan"
        return None
    taken = parameterised(cwd, pin).get(recipe)
    if taken is None:
        if args:
            return f"{recipe} at {pin[:12]} has queue arguments outside the validated default plan"
    elif list(args) not in queue_args(cwd, pin, recipe) or len(args) != taken:
        # a parameterised validator covers exactly the queue rows the commit carries
        return f"{recipe} at {pin[:12]} has queue arguments {','.join(args) or '(none)'} that no validated queue row carries"
    runs = read_checks()
    checks = runs.get("check_runs", [])
    if runs.get("total_count", 0) > len(checks):
        return f"cannot read every check on {pin[:12]}"
    matching = [
        check
        for check in checks
        if check.get("name") == CHECK
        and check.get("head_sha") == pin
        and (check.get("app") or {}).get("slug") == "github-actions"
    ]
    latest = max(matching, key=lambda check: check["id"], default={})
    if (latest.get("status"), latest.get("conclusion")) != ("completed", "success"):
        return f"{CHECK} must succeed for {recipe} at {pin[:12]}"
    if read_manifest is not None:
        return manifest_refusal(cwd, pin, recipe, read_manifest)
    return None


def queue_rows(cwd, at, recipe):
    """The arguments of every queue row of the recipe at `at`, `[]` for a row without `args=`.

    Unlike queue_args, a row with no arguments counts, and a commit without the queue file
    carries no rows."""
    queue = _git(cwd, "show", f"{at}:{QUEUE}")
    if queue.returncode:
        return []
    rows = []
    for line in queue.stdout.splitlines():
        fields = line.split()
        if len(fields) < 2 or fields[0] != recipe or line.lstrip().startswith("#"):
            continue
        given = [f[5:] for f in fields[2:5] if f.startswith("args=")]
        rows.append(given[0].split(",") if given and given[0] else [])
    return rows


def signal_refusal(cwd, pin, recipe, read_checks, queue_at="HEAD", read_manifest=None):
    """Refuse a ready signal whose pin does not carry the queue rows the workstation will run.

    The runner takes a recipe's arguments from the default branch's queue but admits the pin only
    for the rows its own commit carries, so a release's rows merged after the tag commit exist
    only at later commits. Check every row of the default branch's queue (`queue_at`) at the pin.

    A pin that carries rows of its own for the recipe was queued as a run of them. Whether or not
    the recipe has a validator, it is signalled only while the default branch still has a row for
    the recipe and every such row is one the pin carries: an older pin stays signallable after
    unrelated pushes, never after its row was changed or removed.
    """
    carried = queue_rows(cwd, pin, recipe)
    if carried:
        current = queue_rows(cwd, queue_at, recipe)
        if not current:
            return f"{recipe} has no queue row on the default branch any more; {pin[:12]} queued one, so nothing is signalled"
        for args in current:
            if args not in carried:
                return (
                    f"{recipe} at {pin[:12]} does not carry the default branch's queue row "
                    f"{','.join(args) or '(no arguments)'}; signal a commit that carries the queue rows "
                    "(the queue-row merge, not the tag commit)"
                )
    rows = queue_args(cwd, queue_at, recipe) or [[]]
    for args in rows:
        problem = refusal(cwd, pin, recipe, args, read_checks, read_manifest)
        if problem:
            return f"{problem}; signal a commit that carries the queue rows (the queue-row merge, not the tag commit)"
    return None


def queue_branches(cwd, recipe, queue_at="HEAD"):
    """The branch column of every queue row of the recipe (the branch its ready pin must be on)."""
    queue = _git(cwd, "show", f"{queue_at}:{QUEUE}")
    if queue.returncode:
        raise ValueError(f"cannot read {QUEUE} at {queue_at}: {queue.stderr.strip()}")
    rows = [line.split() for line in queue.stdout.splitlines() if not line.lstrip().startswith("#")]
    return sorted({f[1] for f in rows if len(f) > 2 and f[0] == recipe})


def ancestry_refusal(cwd, pin, recipe, queue_at="HEAD"):
    """Refuse a ready pin that is not on the branch the runner requires it to be on.

    bench/await-submit.sh refuses a ready commit that is not an ancestor of origin/<branch>. A
    queue PR's squash-merge has the same tree as its head but a different commit, so the head
    (which carries the rows and passed CI) is not on the branch; its merge commit is."""
    for branch in queue_branches(cwd, recipe, queue_at):
        ref = f"origin/{branch}"
        if _git(cwd, "rev-parse", "-q", "--verify", f"{ref}^{{commit}}").returncode:
            continue  # a branch this checkout cannot see is not judged here; the runner judges it
        if _git(cwd, "merge-base", "--is-ancestor", pin, ref).returncode:
            head = _git(cwd, "rev-parse", "--short=12", ref).stdout.strip()
            return (
                f"{pin[:12]} is not on {branch} (a squash-merged PR's head is not; its merge commit is): "
                f"the runner would refuse it; signal a commit on {branch}, whose head is {head}, that carries the queue rows"
            )
    return None


def _checks(repo, pin):
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo):
        raise ValueError("workstation queue does not name a GitHub repository")
    result = subprocess.run(
        [os.environ.get("GH", "gh"), "api", f"repos/{repo}/commits/{pin}/check-runs?per_page=100"],
        capture_output=True,
        text=True,
        timeout=30,
        check=True,
    )
    checks = json.loads(result.stdout)
    if not isinstance(checks, dict) or not isinstance(checks.get("check_runs"), list):
        raise ValueError("unreadable GitHub check results")
    return checks


def admit(pin, recipe, repo, args):
    """Check the exact ready pin without reading or executing anything from its checkout."""
    if not re.fullmatch(r"[0-9a-f]{40}", pin):
        raise SystemExit("benchmark admission needs the exact ready commit")
    try:
        problem = refusal(
            Path.cwd(), pin, recipe, args, lambda: _checks(repo, pin), lambda: _manifest(repo, pin)
        )
    except (ValueError, OSError, subprocess.SubprocessError) as e:
        raise SystemExit(f"cannot verify benchmark validation: {e}") from None
    if problem:
        raise SystemExit(problem)


def signal(pin, recipe, repo):
    """Run at signal time, before the ready tag moves, against the default branch's queue."""
    if not re.fullmatch(r"[0-9a-f]{40}", pin):
        raise SystemExit("a ready signal needs the exact commit")
    try:
        problem = ancestry_refusal(Path.cwd(), pin, recipe) or signal_refusal(
            Path.cwd(), pin, recipe, lambda: _checks(repo, pin), read_manifest=lambda: _manifest(repo, pin)
        )
    except (ValueError, OSError, subprocess.SubprocessError) as e:
        raise SystemExit(f"cannot verify benchmark validation: {e}") from None
    if problem:
        raise SystemExit(problem)


# ---- content-addressed validation: keys, reuse, manifests ---------------------------------------


def _sha(text):
    return hashlib.sha256(text.encode()).hexdigest()


def live_rows(cwd, at, recipe):
    """The text of every live (uncommented) queue row of the recipe at `at`."""
    queue = _git(cwd, "show", f"{at}:{QUEUE}")
    if queue.returncode:
        return []
    return [
        line
        for line in queue.stdout.splitlines()
        if len(line.split()) >= 2 and line.split()[0] == recipe and not line.lstrip().startswith("#")
    ]


def live_validators(cwd, pin):
    """Validators whose recipe has a live queue row at the pin: the only ones that are validated."""
    return [name for name in recipes(cwd, pin) if live_rows(cwd, pin, name)]


def inputs_spec(cwd, pin):
    raw = _git(cwd, "show", f"{pin}:{INPUTS}")
    if raw.returncode:
        raise ValueError(f"cannot read {INPUTS} at {pin[:12]}: {raw.stderr.strip()}")
    spec = json.loads(raw.stdout)
    if spec.get("version") != KEY_VERSION:
        raise ValueError(f"{INPUTS} at {pin[:12]} is not key version {KEY_VERSION}")
    return spec


def _object(cwd, pin, path):
    """The git object id of a file or directory at the pin ("absent" when it does not exist)."""
    found = _git(cwd, "rev-parse", "-q", "--verify", f"{pin}:{path}")
    return found.stdout.strip() if found.returncode == 0 else "absent"


def _definition_closure(cwd, pin, name):
    """The validator's Justfile definition and every recipe it runs or depends on, transitively."""
    seen, found, todo = set(), [], [f"validate-{name}"]
    while todo:
        recipe = todo.pop()
        if recipe in seen:
            continue
        seen.add(recipe)
        for definition in _just_definitions(cwd, pin, recipe):
            found.append(definition)
            body = definition.replace("\\\n", " ")
            todo += re.findall(r"\bjust\s+(?:--\S+\s+)*([A-Za-z_][A-Za-z0-9_-]*)", body)
            header = body.split("\n", 1)[0]
            if ":" in header and not header.split(":", 1)[1].startswith("="):
                todo += re.findall(r"[A-Za-z_][A-Za-z0-9_-]*", header.split(":", 1)[1])
    return sorted(found)


def _preamble(cwd, pin):
    """Settings, imports and variable assignments that every recipe is evaluated under."""
    result = _git(
        cwd, "grep", "-h", "-E", r"^(set |export |import |mod |[A-Za-z_][A-Za-z0-9_-]* *:=)", pin, "--", *JUSTFILES
    )
    return sorted(result.stdout.splitlines())


def _within(path, roots):
    return any(path == r or path.startswith(r + "/") for r in roots)


def _bench_tree(cwd, pin, unread=()):
    """Hash of every file under bench/ except the queue and the recipes' plans, which the key
    takes per recipe (a queue row or another recipe's plan must not move every key), and the
    `unread` paths of INPUTS: of those only which exist, since that shows in a listing of bench/.

    A pass is stored only if the traced run touched none of them (validate_one), so a run of the
    same key cannot either: up to its first such read, everything it saw is in the key."""
    listing = _git(cwd, "ls-tree", "-r", pin, "--", "bench").stdout.splitlines()
    kept = [l for l in listing if not l.endswith(("\t" + QUEUE,)) and "\tbench/cooperative/" not in l]
    if unread:  # a pin whose INPUTS lists none keeps the key its manifest was written with
        kept = [l for l in kept if not _within(l.split("\t", 1)[1], unread)]
        kept += [f"{u}\t{_object(cwd, pin, u) != 'absent'}" for u in sorted(unread) if u.startswith("bench/")]
    return _sha("\n".join(kept))


def _names(cwd, pin, folder):
    """Hash of the names directly in a directory, for one that validators list but do not read."""
    return _sha(_git(cwd, "ls-tree", "--name-only", pin, "--", folder + "/").stdout)


def static_entry(cwd, pin, name):
    """The default inputs entry: the research directories its definition names, and a build."""
    text = "\n".join(_definition_closure(cwd, pin, name))
    dirs = {os.path.dirname(m) for m in re.findall(r"\b(research/[A-Za-z0-9_./-]+\.(?:py|sh|json))", text)}
    return {"paths": sorted(dirs), "builds": True}


def validation_key(cwd, pin, name):
    """(key, components) for the recipe at the pin.

    Conservative and static (version one): the validator's Justfile definition (and the recipes
    it calls), the plan JSON, the recipe's queue rows, its research directory, all of bench/ but
    the paths INPUTS lists as `unread`, the names in the directories it lists as `listed`, the
    shared tooling and, always, the build inputs (src/ and the manifests). INPUTS may narrow a
    recipe with an explicit entry; the daily full run is what catches a missed input."""
    spec = inputs_spec(cwd, pin)
    entry = spec.get("recipes", {}).get(name) or static_entry(cwd, pin, name)
    parts = {
        "version": KEY_VERSION,
        "definition": _sha("\n".join(_definition_closure(cwd, pin, name))),
        "preamble": _sha("\n".join(_preamble(cwd, pin))),
        "plan": _object(cwd, pin, f"bench/cooperative/{name}.json"),
        "queue_rows": _sha("\n".join(live_rows(cwd, pin, name))),
        "entry": _sha(json.dumps(entry, sort_keys=True)),
        "paths": {p: _object(cwd, pin, p) for p in sorted(entry["paths"])},
        "shared": {p: _object(cwd, pin, p) for p in sorted(spec["shared"])},
    }
    if spec.get("listed"):
        parts["listed"] = {p: _names(cwd, pin, p) for p in sorted(spec["listed"])}
    parts["bench"] = _bench_tree(cwd, pin, spec.get("unread", ()))
    if entry.get("builds"):
        parts["build"] = {p: _object(cwd, pin, p) for p in BUILD_INPUTS}
    return _sha(json.dumps(parts, sort_keys=True)), parts


def manifest_refusal(cwd, pin, recipe, read_manifest):
    """Refuse a pin whose manifest does not show the recipe validated against the pin's own inputs.

    Commits that predate the inputs file have no manifest and keep the check-run gate alone."""
    if _git(cwd, "cat-file", "-e", f"{pin}:{INPUTS}").returncode:
        return None
    if recipe not in live_validators(cwd, pin):
        return (
            f"{recipe} has no live row in {QUEUE} at {pin[:12]}: {CHECK} validates only recipes "
            "with a live row, so nothing validated it"
        )
    manifest = read_manifest()
    if not isinstance(manifest, dict) or manifest.get("commit") != pin:
        return f"{CHECK} wrote no manifest for {pin[:12]} on {STORE}"
    entry = (manifest.get("recipes") or {}).get(recipe) or {}
    if entry.get("status") != "passed":
        return f"the {CHECK} manifest at {pin[:12]} does not show {recipe} passed"
    if entry.get("key") != validation_key(cwd, pin, recipe)[0]:
        return f"the {CHECK} manifest's key for {recipe} is not the key of the inputs at {pin[:12]}"
    return None


def _manifest(repo, pin):
    """The pin's manifest from the store branch, None when it has none."""
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo):
        raise ValueError("workstation queue does not name a GitHub repository")
    result = subprocess.run(
        [os.environ.get("GH", "gh"), "api", "-H", "Accept: application/vnd.github.raw",
         f"repos/{repo}/contents/manifests/{pin}.json?ref={STORE}"],
        capture_output=True,
        text=True,
        timeout=30,
    )
    if result.returncode:
        if "404" in result.stderr or "Not Found" in result.stderr:
            return None
        raise ValueError(f"cannot read the manifest: {result.stderr.strip()}")
    return json.loads(result.stdout)


# ---- what a validator actually reads (strace) ---------------------------------------------------

IGNORED = (".git", "target", ".venv", "node_modules", "__pycache__", ".pytest_cache", ".just", "Justfile")
# Content reads only: a stat is not counted (`git status` stats the whole tree), and neither is
# anything the tree-walking git subcommands open (racy index entries make them hash files).
CONTENT = ("open", "openat", "openat2", "execve", "creat")
WALKERS = ("status", "diff", "ls-files", "update-index", "rev-parse", "worktree", "fetch", "gc", "stash")
_LINE = re.compile(r'^(?:(\d+)\s+)?(\w+)\((?:(?:(?:AT_FDCWD|\d+)<([^>]*)>|AT_FDCWD),\s*)?"((?:[^"\\]|\\.)*)"(.*)')


def _strace_reads(log, root):
    """(files, builds): repo files a traced run opened or executed, and whether it ran rustc."""
    root = os.path.realpath(root)
    reads, builds, walker = set(), False, {}
    for line in Path(log).read_text(errors="replace").splitlines():
        if " = -1 " in line:
            continue
        found = _LINE.match(line)
        if not found:
            continue
        pid, call, dirfd, path, rest = found.groups()
        path = path.encode().decode("unicode_escape", "ignore")
        if call == "execve":
            argv = re.findall(r'"((?:[^"\\]|\\.)*)"', rest)
            walker[pid] = Path(path).name == "git" and any(a in WALKERS for a in argv[1:3])
            if Path(path).name in ("rustc", "cargo"):
                builds = True
        if call not in CONTENT or walker.get(pid):
            continue
        if not os.path.isabs(path):
            path = os.path.join(dirfd or root, path)
        path = os.path.realpath(path)
        if path != root and not path.startswith(root + os.sep):
            continue
        rel = os.path.relpath(path, root)
        if rel == "." or any(part in IGNORED for part in rel.split(os.sep)) or rel == QUEUE:
            continue
        if os.path.isdir(path) and "O_DIRECTORY" not in line:
            continue
        if re.fullmatch(r"target\w{6}/CACHEDIR\.TAG", rel):  # cargo makes target/ under this name first
            continue
        reads.add(rel)
    return reads, builds


# The git commands and options that _git_touches can judge; with any other, a command counts as reading
# everything. First those that take nothing from a commit but its history: what they open themselves
# (a patch, `config -f`) is traced as for any program. Then those whose own reads are not looked at:
# `status` and `update-index --refresh` compare the checkout with its own commit, which CI validates clean.
# An option listed with `=` takes a value, and only in that form.
GIT_TRACED = {
    "rev-parse": "-q --quiet --verify --short --short= --abbrev-ref --show-toplevel --git-dir --absolute-git-dir"
                 " --git-common-dir --path-format= --is-shallow-repository --is-inside-work-tree",
    "rev-list": "-1 -n --max-count= --count --first-parent --parents --reverse --no-merges",
    "merge-base": "--all --is-ancestor", "symbolic-ref": "-q --quiet --short", "tag": "-l --list",
    "apply": "--check -q --quiet -R --reverse -p0 -p1 --recount --no-index --unidiff-zero --whitespace=",
    "config": "-f --file --file= -l --list -z --get --get-all --get-regexp --get-urlmatch --bool --int --type= --global --local",
    "hash-object": "-w --stdin", "fetch": None, "ls-remote": None, "remote": None, "init": None, "--version": None,
}
GIT_UNSEEN = {
    "status": None, "update-index": "-q --refresh --really-refresh", "cat-file": "-e -p -s -t",
    "diff": "--quiet --exit-code --name-only --name-status --stat --numstat --no-renames --no-ext-diff -z -U0",
    "show": "-q -s --quiet --format=", "grep": "-q -l -n -c -i -w -h -E -F", "ls-files": "-z",
    "ls-tree": "-r -t -d -l -z --name-only --full-tree", "archive": "--format= --prefix=",
    "checkout": "-q --quiet --detach -f --force", "worktree": "-q --quiet --detach --force",
}
_FROZEN = re.compile(r"(?:[0-9a-f]{40}|(?:v|py-)[0-9]+(?:\.[0-9]+)+)(?:\^\{commit\})?")
_PLAIN = re.compile(r"\.?[A-Za-z0-9_][A-Za-z0-9_./-]*")
_CONFIG = re.compile(r"(?:user|advice|safe|init|gc)\.|core\.quotepath=")


def _git_command(args):
    """(subcommand, its arguments), or subcommand None after an option that could run or read
    something else. Where -C goes is in the trace."""
    args = list(args)
    while args and args[0].startswith("-") and args[0] != "--version":
        option = args.pop(0)
        value = args.pop(0) if option in ("-C", "-c") and args else ""
        if option not in ("-C", "-c", "--no-pager") or option == "-c" and not _CONFIG.match(value):
            return None, []
    return (args[0], args[1:]) if args else ("--version", [])


def _at_or_below(name, path):
    """Whether `name`, relative to a directory unknown, could be `path` or lie in it."""
    name, path = name.split("/"), path.split("/")
    return any(name[:len(path) - i] == path[i:] for i in range(len(path)))


def _could_hold(name, path):
    """The same for a directory that `path` lies in."""
    return f"/{name}/" in f"/{path}/"


def _git_touches(args, head, unread):
    """The `unread` paths whose content or existence a git command could have taken from the commit:
    every one, unless its arguments show otherwise. Git reads objects, not files, so strace cannot say."""
    every = set(unread)
    sub, args = _git_command(args)
    known = {**GIT_TRACED, **GIT_UNSEEN}
    cut = args.index("--") if "--" in args else len(args)
    options, words, paths = [a for a in args[:cut] if a.startswith("-")], [a for a in args[:cut] if not a.startswith("-")], args[cut + 1:]
    if sub not in known or known[sub] is not None and not {re.sub("=.*", "=", o, flags=re.S) for o in options} <= set(known[sub].split()):
        return every
    if (known[sub] is None or sub in ("apply", "config", "hash-object", "symbolic-ref", "tag", "update-index")
            or (sub == "worktree" and words[:1] != ["add"])):
        return set()
    # a path is named after `--`, as REV:path, or by a word that could be one
    history = sub in ("rev-parse", "rev-list", "merge-base") or (sub == "cat-file" and "-e" in options)
    names = paths + [w.split(":", 1)[1] for w in words if ":" in w]
    if history and any(re.search(r"[*?[]|\{(?!commit\})", w) for w in words):  # a pattern; the tree
        return every
    if sub == "cat-file" and history and not all(":" in w or w.endswith("^{commit}") for w in words):
        return every
    if history or (names and (paths or all(":" in w for w in words))):
        if not all(_PLAIN.fullmatch(n) and ".." not in n for n in names):
            return every
        names = [os.path.normpath(n) for n in names + [w for w in words if ":" not in w]]
        return {u for u in unread for n in names if _at_or_below(n, u) or _could_hold(n, u)}
    # the tree of a commit fixed by name, which is not the one validated
    tree = {"worktree": words[2:3] if len(words) == 3 else [], "show": words if len(words) == 1 else [],
            "archive": words[:1], "ls-tree": words[:1]}.get(sub)
    if tree and _FROZEN.fullmatch(tree[0]) and not tree[0].startswith(head):
        return set()
    return every


def _checkout_of(args, head):
    """The directory that a `git worktree add` of the commit validated fills, if it says so plainly."""
    words = [a for a in args if not a.startswith("-")]
    if words[:2] == ["worktree", "add"] and len(words) == 4 and os.path.isabs(words[2]) and words[3] in ("HEAD", head):
        return words[2]
    return None


def _unread_touches(log, root, head, unread):
    """The `unread` paths that a traced run opened, listed, ran or looked for, found or not, or that a
    git command it ran could have read. That is judged by its arguments, for it and the git it runs.
    A worktree it made of the same commit counts as the checkout does. A link that it made to a
    directory that holds one, or a new name for that directory, counts as touching it."""
    roots, lines = [os.path.realpath(root)], Path(log).read_text(errors="replace").splitlines()
    parent, traced, unseen, other, touched = {}, set(), set(), set(), set()
    for line in lines:  # first: a child can run before the line that names it
        born = re.match(r"^(\d+)\s+(?:<\.\.\. )?(?:clone3?|v?fork)\b.* = (\d+)$", line)
        if born:
            parent[born.group(2)] = born.group(1)

    def below(pid, ancestors, until=()):
        seen = set()
        while pid is not None and pid not in seen:
            if pid in ancestors:
                return True
            if pid in until:
                return False
            seen.add(pid)
            pid = parent.get(pid)
        return False

    for line in lines:
        found = _LINE.match(line)
        if not found:
            continue
        pid, call, dirfd, path, rest = found.groups()
        path = path.encode().decode("unicode_escape", "ignore")
        if call == "execve" and " = -1 " not in line:
            if Path(path).name != "git":
                other.add(pid)  # a program that git ran is judged like any other
            elif below(pid, unseen, other) or below(pid, traced):
                continue
            else:
                argv = rest.split("], ", 1)[0]
                args = re.findall(r'"((?:[^"\\]|\\.)*)"', argv)[1:]
                cut_short = "..." in re.sub(r'"(?:[^"\\]|\\.)*"', "", argv + "]")
                (traced if _git_command(args)[0] in GIT_TRACED else unseen).add(pid)
                made = None if cut_short else _checkout_of(args, head)
                if made:
                    roots.append(os.path.realpath(made))
                    continue
                could = set(unread) if cut_short else _git_touches(args, head, unread)
                if could:
                    print(f"could read an unread path: git {' '.join(args)}", file=sys.stderr)
                touched |= could
                continue
        if call.startswith("mkdir") or call != "chdir" and below(pid, unseen, other):
            continue
        moves = call.startswith(("symlink", "rename"))
        if call.startswith("symlink") and not os.path.isabs(path):  # relative to where the link is
            link = re.match(r', (?:(?:AT_FDCWD|\d+)<([^>]*)>, )?"((?:[^"\\]|\\.)*)"', rest)
            at = os.path.join(link.group(1) or "", link.group(2)) if link else ""
            dirfd = os.path.dirname(at) if os.path.isabs(at) else None
        if not os.path.isabs(path) and dirfd is None:  # relative to a directory the log does not give
            tail = re.sub(r"^(?:\.\.(?:/|$))+", "", os.path.normpath(path))
            touched |= {u for u in unread if _at_or_below(tail, u)
                        or moves and (tail in ("", ".") or _could_hold(tail, u))}
            continue
        seen = [os.path.realpath(path if os.path.isabs(path) else os.path.join(dirfd, path))]
        seen += re.findall(r" = \d+<(/[^>]*)>$", line)  # what it opened, by a link that may be gone since
        for u in unread:
            places = [os.path.join(top, u) for top in roots]
            if any(_within(at, places) or moves and any(_within(place, [at]) for place in places) for at in seen):
                touched.add(u)
    return touched


def _covered(rel, spec, entry):
    declared = list(entry["paths"]) + list(spec["shared"]) + (list(BUILD_INPUTS) if entry.get("builds") else [])
    return rel in spec.get("listed", ()) or any(rel == d or rel.startswith(d.rstrip("/") + "/") for d in declared)


def uncovered_reads(reads, builds, spec, entry):
    """Reads the key does not hash. A build the entry does not declare is itself one."""
    missed = sorted(rel for rel in reads if not _covered(rel, spec, entry) and not rel.startswith("bench/cooperative/"))
    if builds and not entry.get("builds"):
        missed.append("(a rustc build: the entry must declare builds)")
    return missed


def validator_commands(root, name):
    taken = parameterised(root, "HEAD")
    if name not in taken:
        return [["just", f"validate-{name}"]]
    commands = []
    for args in queue_args(root, "HEAD", name):
        if len(args) != taken[name]:
            raise SystemExit(f"{name}: queue args {args} do not fit its validator")
        commands.append(["just", f"validate-{name}", *args])
    return commands


def run_traced(root, name):
    """Run the recipe's validators under strace: (status, reads or None, builds, output tail)."""
    tracer = shutil.which("strace")
    head = _git(root, "rev-parse", "HEAD").stdout.strip()
    unread = inputs_spec(root, "HEAD").get("unread", ())
    if tracer is None and os.environ.get("AB_REQUIRE_TRACE"):
        raise SystemExit("strace is required to verify the declared inputs")
    reads, builds, tail = set(), False, ""
    for command in validator_commands(root, name):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp, "strace.log")
            argv = [tracer, "-f", "-y", "-qq", "-s", "512", "-e", "trace=%file,%process", "-o", str(log), *command] if tracer else command
            run = subprocess.run(argv, cwd=root, capture_output=True, text=True)
            tail = (run.stdout + run.stderr)[-4000:]
            sys.stderr.write(tail)
            if tracer and log.exists():
                got, built = _strace_reads(log, root)
                reads |= got | _unread_touches(log, root, head, unread)
                builds |= built
        if run.returncode:
            return "failed", (reads if tracer else None), builds, tail
    return "passed", (reads if tracer else None), builds, tail


def _run_info():
    run, repo, server = os.environ.get("GITHUB_RUN_ID"), os.environ.get("GITHUB_REPOSITORY"), os.environ.get("GITHUB_SERVER_URL", "https://github.com")
    return {"run_id": run, "run_url": f"{server}/{repo}/actions/runs/{run}" if run and repo else None,
            "attempt": os.environ.get("GITHUB_RUN_ATTEMPT"), "event": os.environ.get("GITHUB_EVENT_NAME")}


def validate_one(root, name, out):
    """One matrix leg: validate the recipe at HEAD and report the key, status and unhashed reads."""
    pin = _git(root, "rev-parse", "HEAD").stdout.strip()
    key, _ = validation_key(root, pin, name)
    status, reads, builds, tail = run_traced(root, name)
    spec = inputs_spec(root, pin)
    entry = spec.get("recipes", {}).get(name) or static_entry(root, pin, name)
    missed = uncovered_reads(reads, builds, spec, entry) if reads is not None else []
    unread = spec.get("unread", ())
    wrong = [m for m in missed if _within(m, unread)]
    # bench/ is hashed whole but for `unread`
    missed = [m for m in missed if m in unread or not (m in wrong or _within(m, ("bench",)))]
    wrong = [m for m in missed if m in unread]
    # Reuse is only as good as the key: a PR or push records the miss as a warning, the daily
    # run (no reuse) fails on it and opens the issue that names the input. A path that INPUTS says
    # nothing reads is refused at once: a stored pass must not vouch for it.
    if status == "passed" and (wrong or (missed and os.environ.get("FULL") == "true")):
        status = "uncovered"
    if wrong:
        print(f"::error::{name} reads {', '.join(wrong)}, which {INPUTS} lists as unread: take it off "
              "that list, or name it in this recipe's own entry there")
    result = {"recipe": name, "key": key, "commit": pin, "status": status, "uncovered": missed,
              "builds": builds, "tail": tail[-1500:], **_run_info()}
    Path(out).write_text(json.dumps(result, indent=1, sort_keys=True))
    if missed:
        print(f"::warning::{name} read inputs its key does not hash: {_some(missed)}")
    return status == "passed"


# ---- plan, aggregate, the store -----------------------------------------------------------------


def fetch_store(root, dest):
    """A checkout of the STORE branch at `dest`, a new orphan one when the branch does not exist."""
    dest = Path(dest)
    fetched = _git(root, "fetch", "-q", "--no-tags", "origin", f"+{STORE}:refs/remotes/origin/{STORE}")
    if fetched.returncode == 0:
        subprocess.run(["git", "worktree", "add", "-q", "--detach", str(dest), f"refs/remotes/origin/{STORE}"], cwd=root, check=True)
    else:
        dest.mkdir(parents=True, exist_ok=True)
        subprocess.run(["git", "init", "-q", "-b", STORE], cwd=dest, check=True)
        url = _git(root, "remote", "get-url", "origin").stdout.strip()
        subprocess.run(["git", "remote", "add", "origin", url], cwd=dest, check=True)
    return dest


def passed_record(store, name, key):
    path = Path(store, "passed", name, f"{key}.json")
    return json.loads(path.read_text()) if path.is_file() else None


def plan(root, store, full):
    """Which live recipes need validating at HEAD, which reuse a stored pass."""
    pin = _git(root, "rev-parse", "HEAD").stdout.strip()
    live, todo, reused = live_validators(root, pin), [], {}
    for name in live:
        key, _ = validation_key(root, pin, name)
        record = None if full else passed_record(store, name, key)
        if record:
            reused[name] = record
        else:
            todo.append(name)
    return {"commit": pin, "live": live, "todo": todo, "reused": sorted(reused), "skipped": sorted(set(recipes(root, pin)) - set(live))}


def _some(names, most=40):
    """The first names of a list: a validator that copies the checkout reads thousands."""
    return ", ".join(names[:most]) + (f" and {len(names) - most} more" if len(names) > most else "")


def stale_report(stale):
    """One issue for a daily run: every recipe that failed where a stored pass said its key was good.

    `stale` is a list of (name, key, record, result)."""
    lines = [f"The daily full validation (no reuse) failed {len(stale)} recipe(s) whose key had passed, so "
             "the commit-keyed reuse would have called them good. For each, the input the key missed:", ""]
    for name, key, record, result in stale:
        missed = result.get("uncovered") or []
        was = f" (passed in {record['run_url']})" if record and record.get("run_url") else ""
        lines.append(f"- `{name}`, key `{key[:16]}`{was}: " + (
            "read " + _some([f"`{m}`" for m in missed]) + " outside its key"
            if missed else "no file outside the key was observed; the input is outside the tree "
            "(a git ref or tag, a pinned commit, the network, the clock or the runner image)"))
    lines += ["", f"Add each file to the recipe's entry in `{INPUTS}` (or hash it into the key), or fix the recipe.", ""]
    for name, key, record, result in stale:
        lines += [f"<details><summary>{name} log tail</summary>", "", "```", (result.get("tail") or "").strip()[-800:], "```", "</details>", ""]
    lines.append(f"Failing run: {stale[0][3].get('run_url')}")
    names = ", ".join(n for n, *_ in stale)
    return f"{CHECK}: the key missed an input ({names})"[:200], "\n".join(lines)


def open_issue(repo, title, body):
    if os.environ.get("AB_ISSUE_DRY"):
        print(f"ISSUE {title}\n{body}")
        return
    # the body by stdin: one argument holds at most 128 KiB, and the run that failed on that said nothing
    subprocess.run([os.environ.get("GH", "gh"), "issue", "create", "-R", repo, "--title", title, "--body-file", "-"],
                   input=body[:60000], text=True, check=True)


def _write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(data, indent=1, sort_keys=True) + "\n")


def aggregate(root, store, results, full, repo):
    """Gather the matrix legs, write passed keys and the commit's manifest into the store.

    Returns (ok, wrote). A recipe is validated by a leg of this run or by a stored pass of its
    key; a full run takes no stored pass."""
    pin = _git(root, "rev-parse", "HEAD").stdout.strip()
    store, results = Path(store), Path(results)
    found = {}
    for path in sorted(results.rglob("*.json")) if results.is_dir() else []:
        leg = json.loads(path.read_text())
        found[leg["recipe"]] = leg
    now = subprocess.run(["date", "-u", "+%Y-%m-%dT%H:%M:%SZ"], capture_output=True, text=True).stdout.strip()
    manifest = {"commit": pin, "full": full, "at": now, "live": [], "recipes": {}, "skipped": []}
    manifest["skipped"] = sorted(set(recipes(root, pin)) - set(live_validators(root, pin)))
    failures, stale = [], []
    for name in live_validators(root, pin):
        key, parts = validation_key(root, pin, name)
        manifest["live"].append(name)
        leg, stored = found.get(name), passed_record(store, name, key)
        if leg and leg["status"] == "passed" and leg["key"] == key and leg["commit"] == pin:
            record = {"recipe": name, "key": key, "commit": pin, "at": now, "full": full,
                      "run_id": leg["run_id"], "run_url": leg["run_url"], "components": parts}
            if not stored:
                _write(store / "passed" / name / f"{key}.json", record)
            manifest["recipes"][name] = {"key": key, "status": "passed", "reused": False, "validated_by": record["run_url"] or record["run_id"], "run_id": leg["run_id"]}
        elif stored and not full and not leg:
            manifest["recipes"][name] = {"key": key, "status": "passed", "reused": True, "validated_by": stored.get("run_url") or stored.get("run_id"), "run_id": stored.get("run_id"), "validated_at": stored.get("commit")}
        else:
            failures.append(name)
            manifest["recipes"][name] = {"key": key, "status": "failed" if leg else "missing"}
            if full and leg:
                record = passed_record(store, name, key)
                if record or leg["status"] == "uncovered":
                    stale.append((name, key, record, leg))
    if stale:
        open_issue(repo, *stale_report(stale))
    if full:
        _write(store / "daily" / f"{now[:10]}.json", manifest)
    elif not failures:
        _write(store / "manifests" / f"{pin}.json", manifest)
    summary = f"{len(manifest['live'])} live, {sum(1 for r in manifest['recipes'].values() if r.get('reused'))} reused, " \
              f"{sum(1 for r in manifest['recipes'].values() if r['status'] == 'passed' and not r.get('reused'))} validated, {len(failures)} failed, {len(manifest['skipped'])} without a live row"
    print(summary)
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as out:
            out.write(f"### {CHECK}\n\n{summary}\n\n| recipe | key | |\n|---|---|---|\n")
            for name, row in sorted(manifest["recipes"].items()):
                out.write(f"| {name} | `{row['key'][:12]}` | {'reused' if row.get('reused') else row['status']} |\n")
    if failures:
        print(f"::error::not validated: {', '.join(failures)}")
    return not failures


def publish_store(store):
    """Commit and push the store, retrying when another run pushed first (every path is unique)."""
    store = Path(store)
    subprocess.run(["git", "add", "-A"], cwd=store, check=True)
    if not _git(store, "status", "--porcelain").stdout.strip():
        return
    ident = ["-c", "user.name=github-actions[bot]", "-c", "user.email=41898282+github-actions[bot]@users.noreply.github.com"]
    subprocess.run(["git", *ident, "commit", "-q", "-m", "ab-recipe-validation: passed keys and manifest"], cwd=store, check=True)
    for attempt in range(6):
        pushed = _git(store, "push", "-q", "origin", f"HEAD:refs/heads/{STORE}")
        if pushed.returncode == 0:
            return
        print(pushed.stderr.strip())
        if _git(store, "fetch", "-q", "origin", STORE).returncode == 0:
            subprocess.run(["git", *ident, "rebase", "-q", "FETCH_HEAD"], cwd=store, check=True)
    raise SystemExit(f"could not push {STORE}")


def trace(root, name, write):
    """Run the validator under strace and propose (or write) its inputs entry."""
    status, reads, builds, _ = run_traced(root, name)
    if reads is None:
        raise SystemExit("strace is not available")
    paths = set()
    for rel in reads:
        parent = os.path.dirname(rel)
        if rel.startswith("research/") and parent.count("/") >= 1:
            paths.add(parent)  # a research directory whole
        elif not any(rel == b or rel.startswith(b + "/") for b in BUILD_INPUTS):
            paths.add(rel)
    paths = {p for p in paths if not any(p != q and p.startswith(q + "/") for q in paths)}
    entry = {"paths": sorted(paths), "builds": builds}
    print(json.dumps({name: entry, "status": status}, indent=1))
    if write:
        spec_path = Path(root, INPUTS)
        spec = json.loads(spec_path.read_text())
        spec["recipes"][name] = entry
        spec["recipes"] = dict(sorted(spec["recipes"].items()))
        spec_path.write_text(json.dumps(spec, indent=1) + "\n")
    return status == "passed"


def run_validators(root, only=None):
    """Run each declared dry run with the recipe checkout and its own build."""
    for recipe in recipes(root, "HEAD"):
        if only is None or recipe in only:
            for command in validator_commands(root, recipe):
                subprocess.run(command, cwd=root, check=True)


def _out(**values):
    path = os.environ.get("GITHUB_OUTPUT")
    for k, v in values.items():
        line = f"{k}={json.dumps(v) if not isinstance(v, str) else v}"
        print(line)
        if path:
            with open(path, "a") as f:
                f.write(line + "\n")


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    match sys.argv[1:]:
        case []:
            run_validators(root)
        case ["admit", pin, recipe, repo, *args]:
            admit(pin, recipe, repo, args)
        case ["signal", pin, recipe, repo]:
            signal(pin, recipe, repo)
        case ["store", dest]:
            fetch_store(root, dest)
        case ["plan", store, *flags]:
            p = plan(root, store, "--full" in flags)
            _out(todo=p["todo"], live=str(len(p["live"])), reused=str(len(p["reused"])))
            print(json.dumps(p, indent=1))
        case ["validate", name, out]:
            sys.exit(0 if validate_one(root, name, out) else 1)
        case ["aggregate", store, results, *flags]:
            ok = aggregate(root, store, results, "--full" in flags, os.environ.get("GITHUB_REPOSITORY", ""))
            if "--no-publish" not in flags:
                publish_store(store)
            sys.exit(0 if ok else 1)
        case ["trace", name, *flags]:
            sys.exit(0 if trace(root, name, "--write" in flags) else 1)
        case _:
            raise SystemExit(
                "usage: ab_recipe_ci.py [admit PIN RECIPE REPO [ARGS...] | signal PIN RECIPE REPO | "
                "store DIR | plan STORE [--full] | validate RECIPE OUT | aggregate STORE RESULTS [--full] | trace RECIPE [--write]]"
            )
