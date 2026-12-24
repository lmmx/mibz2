"""Tree inputs for release qualification and physical evidence reuse.

The release build determines whether a batch needs a new physical gate. The
measurement inputs determine whether a measurement can transfer to another tree.
Unknown release inputs count conservatively as build and worker-cost inputs.
"""

from pathlib import PurePosixPath

CHECK_ONLY_WORKFLOWS = (
    "no-ai-attribution.yml",
    "frontier.yml",
    "channel-routing.yml",
    "run-signal.yml",
    "site.yml",
    "pre-commit.yml",
    "ready.yml",
)
NON_PERFORMANCE_PREFIXES = (
    "docs/",
    "frontier/",
    "bench/",
    "benches/",
    "examples/",
    "tests/",
    "research/",
    ".claude/",
)
NON_PERFORMANCE_EXACT = frozenset(
    {
        "README.md",
        "CHANGELOG.md",
        "LICENSE",
        "LICENSE-MIT",
        "LICENSE-APACHE",
        "CONTRIBUTING.md",
        "CLAUDE.md",
        "AGENTS.md",
        "GEMINI.md",
        "CHATGPT.md",
        "zensical.toml",
        "taplo.toml",
        ".gitignore",
        ".editorconfig",
        "SECURITY.md",
        "CITATION.cff",
        # Check-only GitHub workflows: none builds, packages or publishes the crate or the
        # wheels, so none can change the shipped decoder. Exact files only; the rest
        # of .github/ (CI.yml builds the wheels, deploy.yml publishes) stays fail-closed, and a
        # workflow added here must be re-audited whenever it gains a build or publish step.
        *(f".github/workflows/{name}" for name in CHECK_ONLY_WORKFLOWS),
    }
)

# The i9 recipe builds the candidate's ab and windows examples, generates
# corpora with ab and tests/common, and reads the pinned Wikidata specification.
# Runner/scorer changes participate in cross-candidate reuse. The verifier can
# still read archived data for its exact candidate after those tools evolve.
MEASUREMENT_EXACT = frozenset(
    {
        ".just/release-preflight.just",
        "bench/primary_tradeoff.py",
        "bench/release_preflight.py",
        "bench/wikidata.json",
        "examples/ab.rs",
        "examples/windows.rs",
    }
)
MEASUREMENT_PREFIXES = ("tests/common/", "examples/ab/", "examples/windows/")

# These inputs govern separate validation jobs. They remain part of those jobs'
# equivalence checks. CI.yml enforces full builds for release tags itself.
SEPARATE_VALIDATION = frozenset(
    {
        ".github/ci_scope.py",
        ".github/workflows/test.yml",
        ".github/workflows/bench.yml",
        ".just/bench.just",
    }
)

# The publication controller is conservative for build equivalence, but it
# does not compile the native worker-count sweep.
PUBLICATION_CONTROL = frozenset({".github/workflows/deploy.yml", ".just/ship.just"})

# Python build/delivery can affect §3.5 without changing the native worker
# cost model. Rust/compiler inputs and unknown build paths remain conservative.
PYTHON_EXACT = frozenset({"pyproject.toml", "uv.lock"})


def classify_paths(paths):
    """Classify Git paths by obligation, using the same scope for all callers."""
    build, worker, measurement, metadata, validation = [], [], [], [], []
    for path in sorted(set(paths) - {""}):
        path = str(PurePosixPath(path.removeprefix("./").lstrip("/")))
        if path in MEASUREMENT_EXACT or path.startswith(MEASUREMENT_PREFIXES):
            measurement.append(path)
        elif path in SEPARATE_VALIDATION:
            validation.append(path)
        elif path in NON_PERFORMANCE_EXACT or path.startswith(NON_PERFORMANCE_PREFIXES):
            metadata.append(path)
        else:
            build.append(path)
            if (
                path not in PYTHON_EXACT
                and path not in PUBLICATION_CONTROL
                and not path.startswith("python/")
            ):
                worker.append(path)
    return {
        "performance_relevant": sorted(build + measurement),
        "release_build": build,
        "measurement": measurement,
        "worker_cost": worker,
        "non_performance": sorted(metadata + validation),
        "separate_validation": validation,
        "requires_i9_gate": bool(build),
        "requires_recalibration": bool(worker),
    }
