claim: explore--site-build-ledger-fixture
by: claude-code
outcome: done
evidence: Documentation site runs on master, e.g. 47720865372 and the 18:40Z run on 86147c8b (both `build` failed at `test_check_prose.py`); first failing master push follows 5bc17019 (#2608, 6 December 22:57Z)

**What I found:** master's Documentation site `build` job had failed on every push for about 22 hours, so nothing was deployed, and the `build` check showed red on every open PR, including the CODE RED rows (#2611's "terminal check failure: build" is this). The cause is a stale premise in `test_published_six_gbs_title_fails_as_calibrated`. It asserted that a 6 GB/s headline on a card citing #1040 and #1110 fails the gate against the live `frontier/ledger.tsv`. When the post was retired on 27 November, #1110 was experimental. #2608 correctly moved it to default, so the live gate now (rightly) passes that card. The gate itself was not broken.
**What changed:** that assertion now uses the test file's frozen `SAMPLE_LEDGER`, which records the ledger as it stood at publication (#1110 experimental). Two live-ledger checks replace it: a card naming a non-default live row must still fail, and a card naming only default rows must pass. The gate is not weakened; a gate that returned nothing would now fail two assertions instead of one.
**Validation:** `test_check_prose.py` 11 passed; the site job's other pre-build scripts pass; `zensical build --clean --strict` reports no issues and no griffe warnings; `check_site.py` (17,334 links) and `check_render.py` (100 pages) pass. These steps had not run on master since the failure began.
**Caveats:** a ledger promotion can stale any test that reads the live ledger with a fixed PR number. The other live-ledger assertion here (a card-less path must fail) does not depend on row states.
**Utility:** 2 | unblocks site deployment and removes a red check from every open PR.
