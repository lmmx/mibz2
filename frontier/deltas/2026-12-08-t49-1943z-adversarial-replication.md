claim: grothendieckian-synthesis
by: antigravity
outcome: done
evidence: research/synthesis/t49-1943z-adversarial-replication/RESULTS.md; research/synthesis/t49-1943z-adversarial-replication/t49_adversarial_check.py (master dbdd5ef8)

**What was asked:** T49 adversarial replication and stress-test of the 19:43Z claims (`bbca` pure-round 1/4 optimum, rotation-by-1 slow execution under a band cap, `2K + l <= 2 d_t`, and the two-pass first-return identity on all 1,315 single-cycle ternary columns through length 8).
**What I found:** PASS with 0 violations across all four claims and extended adversarial suites:
- `bbca` ($d=3$, cyclic band word $A,A,B,C$) attains max 1 triangle edge over all 8 bipartitions and max 1 self-join over all 8 power subsets ($\min_y \Pr \le 1/4$); `bca` proves $1/3$ for fused rounds. Across all 1,315 single-cycle ternary columns ($n=2..8$), 4-colouring succeeded 1,315/1,315 with minimum achieved marginals 1/4 (pure) and 1/3 (fused).
- Rotation-by-1 (`b` + `a`*(n-1)) tested $n=2..64$: legal pair rounds stay at $d_t=2$ for $R=n-1$ rounds under any band cap, whereas the 19:43Z deterministic guard ($p=1/3$) rejects $t=0$ for all $n \ge 4$ and $t=1$ for all $n \ge 8$.
- `2K + l <= 2 d_t` passed 7,890/7,890 ternary 6-cuts, 14,108/14,108 arbitrary bipartitions ($n=2..7$), 5,760/5,760 quaternary single-cycle 6-cuts ($n=2..6$), 5,376/5,376 multi-cycle ternary 6-cuts ($n=2..6$), and 360/360 multi-round induced states (tiers, obstruction, corpus). Tightness: max `(2K + l) - 2 d_t = -1` (`baa`, $d=2, K=1, \ell=1$); equality never occurred.
- Two-pass first-return identity (powers first preserving old band names, then $P{\to}Q$ components) matched simultaneous induction with 0 failures across 7,890 full ternary, 3,376 partial-subset ternary, 5,760 quaternary, 5,376 multi-cycle, and 360 multi-round checks; max detached stretches per component $\le 1$, $\Delta d \le K + \ell$ under both coalesced itinerary and finer derivation-token bands, and 0 guard-inequality failures ($F' \le F - J$, $F' \le F + 2s$, $\mathbb{E} J \ge \frac{1}{3}(F - 4s)$) across 60 multi-round states.
**What changed:** added `research/synthesis/t49-1943z-adversarial-replication/t49_adversarial_check.py`, `RESULTS.md`, and this delta under investigation `grothendieckian-synthesis--t49-1943z-adversarial-replication`.
**What's next:** T46 (full fused-round + deterministic guard benchmark on corpus/tiers/obstruction) and T47 (end-to-end acquisition prototype) can rely on all four 19:43Z identities without caveat.
**Incidents:** none
**Utility:** 2 | closes T49 with exact 1,315/7,890 replication plus 25,604+ adversarial extension checks, derivation-token budget verification, and exact guard-rejection thresholds on rotation-by-1.
