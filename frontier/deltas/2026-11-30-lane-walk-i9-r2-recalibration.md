claim: lane-walk-text-regression-repair
by: codex
outcome: partial
evidence: origin/evidence 17e598414d70565e7c7725bd3b4487c157d94586, recalibrate-0523-r2/run-20261130T170042Z.tar.gz, SHA-256 1b6acc9110ad0740763bad83ef8e6e37bd3e8772c54e538b2a557e07489c0194; recipe a1e58ca221a6d90d6921643ecb86cbfabe61941a; decoder c0e9725a41b21c9982ea11db3c4758e169eb370b

**Physical worker-count recalibration (§5c).** Both families kept the shipped worker counts on the updated release candidate. The archive matches its sidecar, `commit.txt` names the frozen recipe, and `pin.txt` identifies the decoder and Cargo inputs. Running the recipe's two invocations of `bench/two_arm.py` on the archived environment and raw JSONL reproduced both verdict files byte for byte (648 pinned and 1,152 unpinned observations).

At family α = 0.025, the two pinned alternatives that improved Wikidata both lost on text. At 10 threads, 8 workers/32 slots measured 0.9254 [0.9182, 0.9327] on Wikidata and 1.1139 [1.0830, 1.1457] on text. At 4 threads, the lazy 3/12 alternative measured 0.8767 [0.8616, 0.8920] and 1.0281 [1.0152, 1.0410], respectively. Ratios compare each alternative with the shipped reference at the same count. The unpinned family retained every reference. The accepted changes at pinned 7 and 9 threads have separate physical evidence at `4730cd2d`.

**Next gate (§3.5).** Use the unchanged 12-round physical preflight on `c0e9725a41b21c9982ea11db3c4758e169eb370b` against v0.5.22 at `88178376434fea67bcdb08db1eecc4f73f2ed1f6`. Read its full primary grid, including text at 8 and 10 threads. The failed preflight for the earlier candidate `d025effb` stands. Release 0.5.23 remains blocked pending a valid passing preflight on the updated candidate.

**Incidents:** none
