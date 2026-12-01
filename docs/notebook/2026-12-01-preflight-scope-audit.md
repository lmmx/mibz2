# Release scope: retain the repair, correct its premise

Consolidation of `preflight-scope-alignment`, audited at `10a0022c9179be1fb8b0400874b05d2e4ce780ea` on 1 December 2026. This is source inspection and read-only classifier evaluation, not a release-gate change or a new verdict on a historical hardware run.

Release 0.5.23 is complete (`frontier/deltas/2026-12-01-release-0-5-23-complete.md`). The between-release repair remains useful, but its original explanation omitted a second input to candidate invalidation.

## The normal path already sees more than the fingerprint

`candidate_invalidation_check` compares `performance_input_fingerprint` **and** classifies the changed paths through `classify_release_paths`. That classifier dynamically imports `bench/release_preflight.py` when available. Replaying the original comparison, `c0e9725a` to `df39b77b`, with the audited code returns:

- pinned and current fingerprint: `68d94c6faf1d6dca`;
- `invalidated: true`, `safe_metadata_only: false`;
- `changed_perf_paths: [".github/ci_scope.py"]`.

Equal fingerprints therefore do not establish that current `brief` or candidate invalidation misses this edit. This replay does not establish which warning a historical running session displayed. The earlier notebook and release verdicts remain unchanged.

## Remaining differences

The table evaluates each path independently. “Worker” is `classify_paths(...)["requires_recalibration"]`; “Freshness” is the existing post-recalibration predicate, `not is_non_performance_path(path) and path not in TRIM_ONLY_PATHS`. “Fallback” forces the dynamic classifier unavailable and records frontier's performance classification.

| Path | Normal frontier / preflight performance | Worker | Freshness | Fallback performance |
| --- | --- | --- | --- | --- |
| `.github/ci_scope.py` | yes / yes | no | yes | no |
| `.github/workflows/CI.yml` | yes / yes | no | yes | no |
| `.github/workflows/deploy.yml` | yes / yes | no | yes | no |
| `.just/ship.just` | yes / yes | no | yes | no |
| `rust-toolchain.toml` | yes / yes | no | yes | yes |
| `.cargo/config.toml` | yes / yes | no | yes | yes |
| `pyproject.toml` | yes / yes | no | yes | yes |
| `src/open.rs` | yes / yes | yes | yes | yes |
| `examples/ab.rs` | no / no | no | no | yes |
| `docs/example.md` | no / no | no | no | no |
| `unknown-file` | yes / yes | no | yes | yes |

The fallback silently regards every `.github/` and `.just/` path as metadata. Normal preflight classification deliberately treats build and release workflows conservatively. A future fix must preserve fail-closed handling when the dynamic import is unavailable, not merely add `.github/ci_scope.py` to an allowlist.

The freshness predicate is broader than the worker-cost classifier. `pyproject.toml` is the claim's existing example: it invalidates preflight without itself being classified as worker cost. Simply replacing the predicate with `is_worker_cost_path` would also cease invalidating compiler and Cargo build inputs; those need explicit treatment under the existing frozen bar.

`examples/ab.rs` is an opposite mismatch: the normal classifier labels it metadata, but the fingerprint includes it, so an edit can still invalidate the candidate. Resolve the intended measurement-input policy explicitly in the eventual reviewed implementation.

## Reproduction

From the audited checkout, run this standard-library-only inspection. It mutates only an in-memory function binding, never repository files or shared state.

```python
import importlib.util
import sys
sys.path.insert(0, "frontier/tools")
import frontier
spec = importlib.util.spec_from_file_location("preflight", "bench/release_preflight.py")
p = importlib.util.module_from_spec(spec)
spec.loader.exec_module(p)
paths = [".github/ci_scope.py", ".github/workflows/CI.yml",
         ".github/workflows/deploy.yml", ".just/ship.just",
         "rust-toolchain.toml", ".cargo/config.toml", "pyproject.toml",
         "src/open.rs", "examples/ab.rs", "docs/example.md", "unknown-file"]
for path in paths:
    print(path, frontier.classify_release_paths([path]), p.classify_paths([path]),
          not p.is_non_performance_path(path) and path not in p.TRIM_ONLY_PATHS)
r = frontier.candidate_invalidation_check("c0e9725a", "df39b77b")
print({k: r[k] for k in ("invalidated", "safe_metadata_only", "changed_perf_paths",
                        "pinned_fp", "current_fp", "error")})
frontier._load_preflight_classifier = lambda: None
for path in paths:
    print("fallback", path, frontier.classify_release_paths([path]))
```

Decision: **retain and narrow**, with no new claim, priority increase, implementation or gate relaxation. Keep the frozen stop test byte-for-byte; the next implementation needs its prescribed independent review. The present contribution changes the investigation's premise and identifies the actual remaining branches to exercise.
