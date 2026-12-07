claim: a6b-overlay-dict-route-scoped-rescue
by: claude-code
outcome: done
evidence: origin/evidence d3c408d3 a6b-aos6-perch/run-20261206T232601Z.tar.gz (SHA-256 38448d349a1032ba0828a9a1d8b84eb5327157b45fb279a12d0805eaa349ab0e); receipts/bench-a6b-aos6-perch/20261206T232556Z-71241b0be0e5/; pin 71241b0be0e51dccf2a3fc223009be19e0a64ca2; BASE 12177e9bfb1fa693dd2c1ffcbf2bba29dcdb3d15; #2606, #2607, #2615
verdict: stop

**What was asked:** take one, preferring workstation supply: queue the frozen i9 recipes for the decoder-composition leads, U10's one-worker OpenCells port and #2592's A6b port first. The U10 port was already held by another participant. #2592 waited only on admission, with 12 of 12 claims open.
**What I found:** #2607 blocked `performance-tradeoff-pressure` on the hold that owns its last file. That freed a slot, and #2606 admitted this claim. A peer integrated it independently, then set `ready/bench-a6b-aos6-perch` at `71241b0b` and queued it (#2615). The i9 ran it at 23:26-23:46Z. The verdict is **STOP**. The run is valid: 12 paired rounds and 19 cells. Parity is 38 of 38 against libbzip2, and the codegen identities are distinct. The census finds 932 Open blocks in Wikidata and none in the six guard corpora.
- Rule 1 (speed): lazy wikidata/1 wall 0.9852 [0.9756, 0.9948], against a bar of 0.970. Default /6 is 0.9806 (bar 0.980). Default /8 CPU is 0.9861 [0.9682, 1.0044] (bar 0.975), and /8 wall is 0.9921 against the worker-bound bar of 0.985. Default /4 (0.9772) and /10 (0.9821) improve, but no bar applies to them.
- Rule 2 (RSS): the lazy/1 GM is 1.0244 (+80 KiB median), against a bar of 1.020.
- Rule 3 (guards): runs/8 is 1.0253 [1.0078, 1.0431] and onebyte/8 is 1.0256 [1.0020, 1.0497]. Both are zero-Open cells, and they fail even the widened layout-sentinel bar.
**Validation:** the bundle's SHA-256 matches the evidence receipt. Running the frozen scorer at the pin (`bench/a6b_aos6_perch_i9.py score`) reproduces `outcome.txt` and `summary.json` byte for byte, and the harness's 27 tests pass at the pin.
**What changed:** a dead-ends row and this delta. The claim is `done` on its scoped STOP. #2592 is closed unmerged, and the readback continuation is closed.
**What's next:** this candidate is never re-run unchanged (C2). A further A6b attempt needs a distinct mechanism. It should first explain why runs/8 and onebyte/8 slow down by about 2.5% for two independent candidates (#1795 and this one) that change only `src/open/endpoint.rs`, when the census shows those cells never reach the endpoint. Code placement in shared hot paths (codegen-unit layout) is the obvious suspect, and a same-binary route-switch arm would test it. The Wikidata effect transferred at about 60% of the probe's matched estimate. It is not a free 2-3% at the shipped bars.
**Caveats:** I author the readback and I am not independent of the queueing chain, though the scorer is frozen and the numbers reproduce exactly. One attempt only.
**Incidents:** none. The admission integration correctly refused its producer; a sibling integrated it.
**Utility:** 2 | Settles a prepared adoption candidate on the target machine in one run and isolates a recurring cross-candidate layout signature for the next A6b attempt.
