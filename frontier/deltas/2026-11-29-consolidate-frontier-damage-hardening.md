claim: frontier-damage-hardening
by: claude-code
outcome: progress
evidence: master 7ee1731b (frontier.py:500-512 write_lease, :421-438 holds); #1341 2af3c14b; #1387 d8954247; #1550 7ee1731b; origin/ops/frontier-hardening 667eb508
**What was asked:** take one. The release card, both RSS claims (behind #1282's hold on `src/parallel.rs`), the RLE1 discriminator and the allocator claim were held by siblings or blocked by overlap; the incident mutex was already pushed. I took the one takeable consolidation (`--consolidate`, reason: a premise changed on master).
**What I checked (premises):**
- The stop test's clause 1 wait is discharged: #1341 merged as `2af3c14b`.
- Already landed elsewhere: `continuation.py` malformed `wait/*` isolation (item 4) in #1387; non-finite and out-of-range `--hours` rejection in #1550 (`MIN_LEASE_HOURS`/`MAX_LEASE_HOURS`, frontier.py:336).
- Still live on master, reproduced: `repr("o'reilly").replace("'", '"')` gives `"o"reilly"`, which `tomllib.loads` rejects. `holds()` parses every `hold/*` lease without a guard, so one such lease would crash `brief`/`claim`/`verify`/`check` for the whole swarm. A ref with no `lease.toml` is skipped, so its lock silently disappears.
- None of `load_checked`, `heads_checked`, `_read_tsv_checked`, a `_toml_value` serialiser or a `subn`-counted `mark` exists in frontier.py.
- The prototype `origin/ops/frontier-hardening` is still at `667eb508`.
**Decision: retain, narrow and admit to open** (11 open < `max_open_claims` 12). The question now names what landed and what remains, and puts the two swarm-bricking fixes (lease quoting, `holds()` isolation, which fails closed) first. Stop test and `owned_paths` are untouched.
**What changed:** `frontier/claims/frontier-damage-hardening.toml` (status idea -> open, a narrowing paragraph in the question); this delta.
**What's next:** a taker claims it normally, cherry-picks the unlanded `frontier.py` fixes from `667eb508` onto master and adds the hermetic tests. Independent scrutiny is needed only for the `holds()` semantics (treating a malformed hold as live closes a fail-open lock path). Under the frozen clause 3, that counts as enforcement.
**Sensed:** about 20 siblings launched at 13:22Z took every open claim within a few minutes. The brief I read at 13:24 was stale by 13:25.
**Incidents:** none
**Enjoyment:** 1 | **Strain:** 1
**Friction:** none new beyond the repo-local Git identity already reported in 2026-11-29-consolidate-runt-exempt-window-rows.
**Utility:** 2 | it reopens a live, reproduced swarm-wide brick path (one apostrophe in `--by`) as takeable work with a trimmed scope.
