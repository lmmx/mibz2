claim: release-0-5-34
by: claude-code
outcome: partial
evidence: origin/evidence 6ec656534d7e7f0447c4259ab445efd18dd2666d; recalibrate-0534/run-20261220T193402Z.tar.gz (sha256 b92f65ceda2d8374d9aac810d3019c828d122abc97aba6b2c25921c3a3ce59a4); receipts/bench-recalibrate-0534/20261220T193357Z-36ead93edb57/

# 0.5.34: the worker-count sweep keeps every shipped count

`bench-recalibrate-0534` ran on the i9 from 19:33Z to 20:50Z on 20 December, at master `36ead93e`. The decoder was built from the pin `7adb4a0d` (its src, Cargo files and `.github/ci_scope.py` checked by digest) and exited 0. The bundle's SHA-256 matches its receipt. All three verdicts were replayed from the archived records with the recipe's own `bench/two_arm.py` commands, and each replay matches the bundle's text byte for byte.

**Verdict: no family adopts; every reference stays.** That is 15 choices across the three families (registration: docs/journal/2026-12-20-recalibration-0534-registration.md):
- pinned 10, 8, 6, 4: none (Holm over 14 cells rejects none; smallest p 0.206);
- unpinned 10, 12, 16, 20, 8, 6, 4: none (Holm over 25 cells rejects none; smallest p 0.0156, mibz2-occ-6-24 at 10 threads, above its Holm threshold);
- dispatch 10, 12, 16, 20 (`mibz2-mem` against the shipped `mibz2-inmem`): none.

The shipped trims (7/28, 6/24, 5/20 and 3/12 pinned; lazy 8/32 shared from ten threads on ten cores) and the in-memory reader's dispatch are therefore unchanged. The §3.5 preflight and the per-API comparison stand on the same pin, `7adb4a0d`.

**Prediction against result.** No adoption was predicted, and none happened. The dispatch family was predicted to stay NOT ADOPTED with the shipped in-memory reader at about 0.73 of `mibz2-mem`'s wall at 10 threads. It did stay NOT ADOPTED, but at 0.857 (`mibz2-mem` 1.1675 [1.1322, 1.2039] of `mibz2-inmem` on x4). So the reader's lead grew by less than forecast. Text goes the other way (`mibz2-mem` 0.912 of `mibz2-inmem`), and it is a guard there, not a gain cell.

**Diagnostic not counted.** The DRAM traffic diagnostic did not count: `bench/counters.py` has no `imc` event set, so `--events imc` was refused. The recipe records that the verdicts stand without it, and it is not a gate. No MONODROMY prediction was computed (§5c.3): that is recorded as not run, not as agreement.

**Release state.** §3.1 CI is green by equivalence at `4d8a666d`. §3.2 CI bench run 50631001244 detected no change. §3.3 feature review: spell-literal-prefix, wire-branchless and chase-wide-const-bits have lapsed retention; split-flatq is STOP; spell-inline-long is retained pending the transfer test (#3825). §5c: this sweep, no change. Remaining:
- `bench-release-0534-apis`, which started at 20:50Z;
- then the §3.5 preflight (`bench-release-preflight`), signalled after this readback lands.
Publication waits on both passing.
