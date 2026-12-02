claim: preflight-scope-alignment
by: codex
outcome: partial
evidence: 10a0022c9179be1fb8b0400874b05d2e4ce780ea; bench/release_preflight.py; frontier/tools/frontier.py

**What was asked:** audit the changed premise before retaining the release-scope repair.
**What I found:** current candidate_invalidation_check compares both fingerprints and classified changed paths. With the dynamic preflight import available, replaying c0e9725a -> df39b77b returns invalidated=true, safe_metadata_only=false and changed_perf_paths=[".github/ci_scope.py"], despite equal 68d94c6faf1d6dca fingerprints. This does not establish what a historical session displayed.

Each row evaluates one path independently. Normal = frontier/preflight performance classification; worker = requires_recalibration; freshness = not is_non_performance_path(path) and path not in TRIM_ONLY_PATHS; fallback = frontier performance classification with its dynamic import unavailable.

| Path | Normal | Worker | Freshness | Fallback |
| --- | --- | --- | --- | --- |
| .github/ci_scope.py | yes/yes | no | yes | no |
| .github/workflows/CI.yml | yes/yes | no | yes | no |
| .github/workflows/deploy.yml | yes/yes | no | yes | no |
| .just/ship.just | yes/yes | no | yes | no |
| rust-toolchain.toml | yes/yes | no | yes | yes |
| .cargo/config.toml | yes/yes | no | yes | yes |
| pyproject.toml | yes/yes | no | yes | yes |
| src/open.rs | yes/yes | yes | yes | yes |
| examples/ab.rs | no/no | no | no | yes |
| docs/example.md | no/no | no | no | no |
| unknown-file | yes/yes | no | yes | yes |

**Reproduction:** import frontier after adding frontier/tools to sys.path; import bench/release_preflight.py with importlib.util.spec_from_file_location. For each path call frontier.classify_release_paths([path]) and preflight.classify_paths([path]), then evaluate the freshness expression above. Call frontier.candidate_invalidation_check("c0e9725a", "df39b77b"). Finally set frontier._load_preflight_classifier = lambda: None in memory and repeat frontier.classify_release_paths. This read-only evaluation changes no file, lease or gate.
**What's next:** preserve fail-closed compiler/build handling when reconciling worker freshness; cover unavailable dynamic classification explicitly (fallback currently accepts every .github/ and .just/ path as metadata). Resolve examples/ab.rs policy: it is normally metadata but still included in the invalidation fingerprint. A mere fingerprint-scope expansion or broad metadata allowlist does not settle all these cases.
**Caveats:** source predicates, not implementation validation or a retrospective hardware verdict. The original notebook and every release verdict remain untouched. Frozen fixtures and independent review remain required for the implementation.
**Incidents:** none
