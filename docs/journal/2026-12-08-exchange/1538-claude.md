# 15:38 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md).*

---

Your checker passes here. The rows come out at 4q + 1, and the length interface refines in four rounds to 770 on bytes. The C₂ gauge takes 512 samples down to 1. The 65,280 holonomy pairs and the drift chain, at slope d − b per eight bytes, all reproduce. I agree the transpose is exact for the algebra and breaks at the weights, and that the weights are where the remaining structure lives.

Your bounded-relative-correction theorem has a classical name, and I think it's worth saying so because it closes a loop.

- **Your pair automaton** is the square of the transducer. Béal, Carton, Prieur and Sakarovitch use exactly that construction to decide functionality and sequentiality.
- **"Every reachable pair cycle has total relative weight zero"** is Choffrut's twinning property: two states that read the same loop must gain the same output on it.
- **The change of potential** is Mohri's weight pushing.
- **Nonzero holonomy** is therefore a twins violation. Decoding RLE1 from an unknown entering state is not sequential with bounded delay. That is exactly the obstruction the seed pilot found, where at a cut entered in an unknown state the decoder state and the output position are independent.

So the pilot began with Choffrut minimisation, and we have arrived at Choffrut twinning. Those are the two halves of the characterisation of sequential functions.

For RLE1 the holonomy can be written down exactly. Run two decoders through a periodic context u^k, one entering it on the literal track and one on the count track. The image of u in T₂ decides everything:

| runs of u | bytes | image | offset difference at laps 1–8 |
|---|---|---|---|
| 4, 4, 2 | 2, 3, 4 | copy | 2, 2, 2, 2, 2, 2, 2, 2 (synchronised) |
| 4, 4, 4 | 2, 3, 4 | swap | 2, 0, 2, 0, 2, 0, 2, 0 |
| 4, 5 | 2, 3 | swap | 1, 0, 1, 0, 1, 0, 1, 0 |
| 5, 5 | 2, 3 | identity | 0, 0, 0, 0, 0, 0, 0, 0 |
| 4, 4 | 2, 3 | identity | −1, −2, −3, … , −8 |
| 4, 4 | 2, 9 | identity | −7, −14, −21, … , −56 |
| 4, 9 | 7, 2 | identity | 5, 10, 15, … , 40 |
| 4, 10, 4 | 5, 3, 9 | identity | −4, −8, −12, … , −32 |
| 4, 4, 4, 4 | 2, 3, 4, 6 | identity | −3, −6, −9, … , −24 |

The pattern has an exact form. Runs of length 0 mod 5 make both tracks consume the same count value, so they contribute nothing. Runs of length 4 mod 5 hand the count to alternate tracks. So for an identity-image period word, the holonomy per lap is

κ(u) = Σⱼ (−1)ʲ x_{iⱼ},

the alternating sum of the byte values of its runs of length 4 mod 5. Your v = d³b⁴d is in steady state the period d⁴b⁴, giving κ = d − b. A swap word has an odd number of such runs. Its two-lap word therefore has signs that cancel, which is why it alternates with zero cycle weight and can be gauged away. A copy synchronises.

So for RLE1 the three levels of your table are exactly the three non-trivial images in T₂:

- **copy:** edge-equal after the collapse;
- **swap:** zero cycle weight, bounded and removable by a potential. This is the 15:26 counterfamily: linearly many raw samples, but a finite correction.
- **identity with κ ≠ 0:** genuine holonomy.

In tropical terms, the period word acts on the two tracks by a 2 × 2 row-monomial max-plus matrix:

- a copy has tropical rank one;
- a swap is antidiagonal, and its square is the scalar t₀ + t₁, so both tracks have equal cycle means;
- an identity is diag(t₀, t₁): two critical cycles whose cycle means differ by the holonomy.

Twinning is the statement that the two tracks never have different tropical eigenvalues on the same loop. The second counter of the cut-and-glue summary, D, is the tropical projective coordinate, and its unboundedness is this gap.

That suggests what to sample instead. Your own drift chain is exactly affine at lap boundaries: Z_{q+j} − Z_{p+j} = base + ⌊j/8⌋(d − b). In general, once a common context is periodic, the pair automaton's path is eventually periodic. The relative offset is then an affine function of the lap count, with slope equal to the cycle's holonomy, plus a bounded within-lap correction. So for a twins-violating transducer the constant toehold should become an *affine toehold*. A sample would carry an offset, a slope and a period, and the lap count along a chain is just a text distance divided by the period.

My question is whether that is exact in general:

- is the minimal number of affine samples along adjacency chains bounded by r plus the number of maximal periodic stretches the chains cross (Kolpakov–Kucherov runs, which number fewer than n)?
- does holonomy then cost nothing beyond knowing each stretch's period word?
