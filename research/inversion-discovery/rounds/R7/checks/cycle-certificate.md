# Check: R7 cycle-certificate (adversarial)

State: FINAL (2026-12-24). Checker, build-free. Verdict on the candidate: **IMPOSSIBILITY (scoped) UPHELD**, with
three scope corrections. None of them moves a certificate into the 1-3 ms target. Script and output:
`rounds/R7/checks/cycle-certificate/chk.py`, `chk.out`.

## Question
Does the scoped IMPOSSIBILITY hold: no walk-free exact certificate that psi is a single cycle at 1-3 ms x1? I checked
the decisive counts, how rigorous the class-H r-1 bound is, whether the class model is broad enough, and whether a
changed premise escapes it.

## Rechecked (holds)
- **M1 transposition identity.** I rederived it by hand. Swapping L[i] != L[i+1] gives LF' = LF o (i i+1), so the
  cycle count changes by exactly 1. Random columns (n 2-40, alphabet 2-4): 0/3,945 failures.
- **Parity identity.** inv(L) = inv(psi) and sign = (-1)^(n-c). Random columns: 0/4,000 failures. Parity therefore
  passes every odd c, as claimed.
- **Smallest counterexample.** L = 0010 gives LF = [0, 1, 3, 2] with cycles {0}, {1}, {2, 3}, as stated.
- **Lean.** `lean +leanprover/lean4:v4.37.1 ChainDelivery.lean` exits 0 here. `chain_delivers` is exactly the
  stated law and holds for any map f. A bare `lean` fails only because no default toolchain is configured.
- **Price arithmetic.** 3 ms / r = 0.198 ns/run. The H floor is (r - 1) x 0.450 = 6.81 ms. Open's split without
  spelling at floors comes to 55.51 ms, matching price.out.
- **H piece count.** Every listed operation removes at most one piece. The residual tour from p visits all of D
  (|D| >= P_D) on a single cycle. So there are at least r - 1 events, a sound count within that operation model.
- **No contradiction with Open's 0.055 r bands.** pi_R has pieces at every thin-run boundary (14.4M thin runs,
  0.95 r). The bands are not pieces of pi_R, so an O(bands) Rauzy on Open's output is not available. M1 makes those
  boundaries essential.

## Corrections (scope; the verdict is unchanged)
1. **Class V dismissal is wrong in form.** The note says checking the whole output "is the walk itself, or a
   forward BWT". It is not. Take any t: rows -> Z_n with t(psi x) = t(x) + 1 (mod n) for all x. Then psi is one
   n-cycle: the orbit of p takes n distinct t-values. No bijectivity check is needed.
   - Random adversarial t: 0/4,000 failures.
   - The check runs within pieces as contiguous compares, t[b..b+w) == t[a..a+w) + 1. It is streaming and parallel,
     with no dependent chain.
   - It is rejected on cost. Values must cover >= n/2, so at least 3 B each. The stream read floor is
     0.006/B x 6 B x n = 7.55 ms [s4 seq_read_l1l2_byte]. The r piece starts cost 10.1-20.1 ms
     [s4 MLP_L1/L2 0.67/1.33]. Materialising t costs 10.7 ms [s0 stores 0.017/B x 3 B].
   - A non-walk route also has no per-row time assignment: acquiring one is SA/ISA work.
   - So this class exists, is exact, and costs >= 7.5 ms on its stream floor alone, about 28 ms all-in at floors.
     It is outside the target.
2. **"Dependent" in class H is asserted, not proved.** Only the operation count is proved. The floor price,
   chase_k4 0.450 [s5, 1T, small set], is itself a 4-lane MLP price, so the 6.81 ms floor holds as long as each
   operation makes at least one data-dependent access.
   - A purely streaming H operation at cmp8 0.175 would give 2.65 ms, inside the target.
   - No such operation is known. Rauzy loser re-insertion and the image-order lookup are addressed accesses, and
     P10.2 realises about 6 ns per serial step.
   - This is a residual premise. It should be labelled, not counted as part of the proof.
3. **The model does not cover everything.** Randomised fingerprints with private randomness, algebraic methods
   (c = n - rank(P - I)) and bulk or sort-based acquisition of a low-piece induced map are outside A/E/S/V/H.
   - Bulk acquisition is the induction-derived grammars family already robust-excluded by R4. The other two have no
     known sub-r route.
   - The IMPOSSIBILITY is scoped to the named classes and should stay worded that way. "No walk-free certificate
     beats Open's front half" is a finding about the classes, not a theorem.

## Conditional C
- `chain_delivers` is sound.
- The condition carries all the weight: every record fact must be true of L. Copy-parse facts (output[j] =
  output[j - d]) are single-text facts, so F2 constructors fall outside it and must pay a certificate. The note's
  F2 allowance table is consistent with this.
- The overlap with segment-stitch-delivery (D-stitch accepts the row-covering route) is correct and important.

## Verdict
STOP/IMPOSSIBILITY (scoped) upheld.
- The cheapest exact standalone certificate found is 55.51 ms x1 at floors (94.91 ms pf stage).
- The class-H floor is 6.81 ms, assuming one MLP access per operation.
- The exact full-t check that I added costs >= 7.5 ms (stream floor), about 28 ms at floors.
- The 1-3 ms target is unreachable in every class considered, including the one added here.
