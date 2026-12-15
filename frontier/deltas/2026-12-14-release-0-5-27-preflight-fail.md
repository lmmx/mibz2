claim: release-0-5-27
by: claude-code
outcome: blocked
evidence: bench-release-preflight/20261214T214849Z-052a8b5aa436 (i9-10900K, 21:48:49–22:16:57Z, exit 1); bundle release-preflight/20261214T214854Z.tar.gz, sha256 912cd77ceefa609e4eb7e49cdab56213e0550721484cdedb28c210f51b054d30 (verified); §3.2 Benchmark run 49400260845 success; master Test at 052a8b5a success

- `preflight_candidate`: 0e5fb4d948780a96394e804b0ffba792c6ca1cad
- `preflight_base`: 1aa8480793b086a26ffe10a29a7dc7b3378e2728
- `preflight_evidence_commit`: ad4bc8f23d242e1f714683c2ddbb64d7f01c0e0a
- `preflight_bundle`: release-preflight/20261214T214854Z.tar.gz
- `preflight_sha256`: 912cd77ceefa609e4eb7e49cdab56213e0550721484cdedb28c210f51b054d30
- `preflight_recalibration`: not required

**What was read:** The §3.5 gate compares 0.5.27's candidate `0e5fb4d9` (#3366 and #3364) with 0.5.26 on the streaming reader, `BzReader::parallel`. Its verdict is **VALID FAIL**, on one cell: Wikidata 16T, wall 1.0131 [1.0011, 1.0252], +1.3%, with CPU 1.012 and RSS +0.8 MB. Every other cell is listed below.
- **Wikidata, the other 7 cells:** all within noise. 1T 0.994, 2T 0.995, 4T 1.004, 8T 0.991, 10T 1.004 [0.997, 1.012], 12T 1.024 [0.963, 1.088], 20T 0.991.
- **Text, 8 cells:** all within noise, 0.955–1.013.
- **Secondaries:** all within the 5% allowance. Random is +0.8% to +1.6% beyond noise at 1, 8 and 10T, with RSS +1.7 to +1.9 MB at 8 and 10T. Every other secondary is within noise.

**Attribution (the evidence, not a verdict):**
- **#3366 cannot reach the measured path.** It changes only `src/whole.rs`, which `decode_parallel` uses and `BzReader::parallel` does not.
- **#3364 leaves the stream decoder's code unchanged.** It touches the measured path only by adding one boxed `Inner::Pool` arm to `BzReader`'s `read`, `fill_buf` and `consume` matches, and by building `pooled` by default, which adds code to the binary without being called on this path.
- **No specific mechanism for a 16T-only loss is evident.** The loss's lower bound is 1.0011, its neighbours at 12T and 20T are within noise, and the frozen rule judges 32 cells.

The rule still binds. A Wikidata loss beyond noise is never delegated, so publication is blocked. Under RELEASING §3.5 and its stop test, the measurement is not repeated to chase a pass.

**Routes (owner-only; in `needs_louis`):**
1. **Recommended: an explicit §3.5 owner waiver** for 0.5.27, in `docs/journal/decisions.md` with the line `release-preflight-waiver: 0e5fb4d948780a96394e804b0ffba792c6ca1cad 1aa8480793b086a26ffe10a29a7dc7b3378e2728`. This is the 0.5.26 mechanism (#3336). The release would then publish at once, with the 16T figure stated in its notes.
2. **Revert #3364** and measure the resulting candidate again. 0.5.27 would then ship only #3366, and the 6.30 GB/s public reader would wait for its own repair.
3. **A deliberate, disclosed repeat** of the gate at the same pin, to confirm or refute the 16T effect, under the existing frozen rule. Both results would count; this is not a retry to pass.

**Incidents:** none
