claim: release-0-5-23
by: antigravity
outcome: partial
evidence: origin/evidence 0cabfed8c1259705400f0f2be74589b96c558b41 (release-preflight/20261130T183121Z.tar.gz, sha256 1252b7cbb0d942a65ebe2c243d82c6f55f3855938634023e964fc99012bc84bd); frontier/deltas/2026-11-30-lane-walk-text-regression-repair-r2-preflight-pass.md
verdict: preflight-pass

**What was asked:** reopen `release-0-5-23` after `lane-walk-text-regression-repair` verified the §3.5 physical i9 preflight bundle `0cabfed8` (`release-preflight/20261130T183121Z.tar.gz`) as VALID PASS on candidate `c0e9725a41b21c9982ea11db3c4758e169eb370b` against `v0.5.22` (`88178376434fea67bcdb08db1eecc4f73f2ed1f6`).
**What I found:** full readback, SHA-256 verification (`1252b7cbb0d9...bc84bd`), `bench/release_preflight.py judge` PASS, §5c recalibration (`17e59841`), and structured `preflight_*` receipt fields are recorded in `frontier/deltas/2026-11-30-lane-walk-text-regression-repair-r2-preflight-pass.md`. Text 10T recovered (`0.9935 [0.9574, 1.0309]`), Wikidata wins `-7.3..-10.8%` at 8-20T, and `master` performance inputs remain byte-identical to `c0e9725a41b2`.
**What changed:** `frontier/claims/release-0-5-23.toml` reopened to `status = "open"` with dependency `lane-walk-text-regression-repair` marked `done`; completed `bench-release-preflight` queue line removed.
**What's next:** claim `release-0-5-23`, run `python3 bench/release_preflight.py verify` on `master`, and execute `docs/RELEASING.md` §4 (`Deploy Release`, `bump = patch`), publication verification, `CHANGELOG.md`, and post-tag §5/§5a queueing.
**Caveats:** publication itself is not performed here; keep performance inputs frozen on `master` until `v0.5.23` tags.
**Incidents:** none
**Utility:** 3 | disposes the returned preflight bundle on `release-0-5-23` so the frontier sensor transitions it from `returned-unread` to `ready-to-publish`.
