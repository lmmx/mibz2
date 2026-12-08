claim: decoder-composition--whole-output-prefault
by: claude-code
outcome: done
evidence: research/composition-probes/whole-output-prefault/README.md, registration.md (frozen b96a77f4), findings.tsv, data/ (SHA256SUMS)
verdict: ROOM (VM evidence only)

**What was asked:** #2752's follow-up 2 (decoder composition, outside the pinned Read contract): `decode_parallel`, and so Python `decompress`, appends the whole output on the reader thread into fresh pages. Is that append on the critical path, and does a helper thread that first-touches the output ahead of the append cut wall at equal CPU and bounded peak memory?
**What I found:** yes on both. Wikidata x4, 4 threads, 15 fresh-process rounds on the session VM: drain-only is 0.778 of shipped wall (assembly is 22% of the call, not overlapped). The candidate (output reserved in doubling epochs, a helper writing one byte per page 8 MiB ahead, at most 2 pieces, the reader copying into the handed-over pieces) is 0.931 paired median (11/15 rounds below 1, the bar exactly), CPU 0.984, VmHWM +25 MiB. Guards all hold: Wikidata at 2 threads 0.984, text x4 1.008, random x2 0.988. Exact sizing is no better (0.956), so the epoch policy costs nothing. 100/100 runs byte-exact by length and CRC.
**What changed:** new probe research/composition-probes/whole-output-prefault/ (registration, probe crate, run and summary scripts, guard-corpus generator, raw data); idea claim `decode-parallel-prefault-output` for the production change. No src/, Cargo.* (root), queue or default edits.
**What's next:** the idea claim: port the p8x2 assembly into src/lib.rs `decode_parallel` (one `set_len`, B5), then a frozen i9 comparison of `decode_parallel` wall, CPU and VmHWM. Faults are cheaper on bare metal, so the i9 share is unknown. The remaining gap to the drain ceiling is mostly the reader's copy, where #2752's calibration says non-temporal stores halve a prefaulted copy; that is the second arm to add there.
**Caveats:** session VM only; the margin on the round count is at the bar; peak RSS rises by up to 24 MiB of touched-ahead pieces, returned by shrink_to_fit; the Python path still pays its owner-gated second copy.
**Incidents:** none
**Utility:** 3 | first measured whole-call lever on the whole-output APIs, shows the serial append is on the critical path (22% of wall on the VM) and hands a ready, bounded production card to the i9.
