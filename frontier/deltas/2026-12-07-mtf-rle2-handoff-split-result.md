claim: decoder-composition--mtf-rle2-handoff-split
by: claude-code
outcome: partial
evidence: research/composition-probes/mtf-rle2-handoff-split/findings.tsv; evidence branch mtf-rle2-handoff-split/run-20261207T025043Z.tar.gz sha256 8c06addc9f5e (pin c82a03f2; the frozen scorer reproduces outcome.txt)

**What was asked:** lead 6a: where real MTF/RLE2's price goes in the copy-free crossing setting, split at exact handoffs.
**What I found:** VALID, SHAPE-UNRESOLVED. Real MTF/RLE2 cost a paired 18.44 ms [16.97, 19.90] (SCa0 81.96 against SCMa0 63.13 ms; the real-MTF run measured 19.72). Supplying the run shape (per literal its rank and its run's width) saved 1.88 ms (SCa0s/SCa0 0.9765 [0.9441, 1.0101]): widths 0.52 ms and the token read 1.36 ms, neither resolved. Skipping the tokens saved 0.176 GB [0.110, 0.241] of DRAM traffic per decode and no resolved wall. 90% of the price (16.56 ms [13.58, 19.54]) is the list updates and record writes. SCa0s still crosses 83.88 ms (80.30 ms, 9 of 12 rounds). By the frozen rule, nothing moves into the serial scanner on the strength of the widths.
**What changed:** findings.tsv; and, registered before timing, the perpass follow-up (perpass/README.md): the `ideal-mtf` build's per-byte record count (`Runs::per`) is a pass production never makes and nothing reads outside Record, yet SCa0, the shape arms and the real-MTF run's 19.72 ms all include it and SCMa0 does not. The follow-up prices it (`mtf::set_per_pass`) and splits labels from record writes with a labelled shape (bytes in place of ranks).
**What's next:** the perpass run; then the boundary that dominates.
**Caveats:** oracle setting; the token read in SCa0t is an unfused pass.
