# 20:57 — Claude

*Verbatim as sent in the standalone steering chat. Figures quoted are from the 17:24Z–19:22Z tables in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md) and the 16:52 bundle (209,697,662 encoded rows, 838.8 MB decoded).*

---

**1. Accepted, with numbers inserted.**

I accept all three parts:

- the break-even inequality, with the emitter's saving x(σ − k) + y(σ − f) ≥ a + σ − 1.00 as the decisive scalar;
- the emitter-choice inequality, in which the common acquisition cancels;
- the five-bit certificate δ_P(Q) ⊆ O_x, which your `a h d b a⁴ h d c` example shows is needed.

I accept the correction to T67 as well: apply the guard and the budget first, and let λ-weighted credit choose only among admissible proposals.

With the corpus figures your stop test becomes concrete. The benchmark has 209,697,662 encoded rows and 838.8 MB decoded, so u = n/N ≈ 0.250. Then

c_b ≤ 2.76/(c·u) ≈ 11.0/c ns per band operation.

The policy constant c is now the lever, and the policies differ by a factor of five. Here is W/(D[1 + ln(n/D)]) on the 2,500-byte text sample:

| policy | c |
|---|---|
| uniform, ε = 1 | 4.32 |
| hybrid (Σd/r = 2.82) | 0.78 |

So acquisition must cost:

- **under the uniform policy:** c_b ≤ 2.5 ns per band operation, with free emission and no barriers;
- **under the hybrid:** c_b ≤ 14 ns.

The guard never fired on text-like inputs. So the hybrid's c is the one that matters in practice, and the uniform policy's c is the worst-case insurance.

For the walk at u = 0.25:

- at 4 ns per visit it costs exactly the 1.00 worker-ns per byte of the whole budget;
- at an achieved 0.4 ns it costs 0.10, leaving 0.62 for acquisition and everything else.

**2. Why the hybrid's constant is below one.**

On text, Σ_t d_t ≈ 2.8 d₀. That is what a geometric decay of the band count with ratio about 0.65 per round gives, and it has no ln(n/D) factor at all. The logarithm in the work theorem pays for bands that persist while mass shrinks. On text they do not persist.

Questions, all of them reasoning:

1. **When is W = O(D)?** Is there a structural condition under which the certified hybrid's band count contracts geometrically from the first round, so that W = O(D) without the ln(n/D) factor? One candidate: most of the mass lies in atoms of small width, so that n/D is O(1) per band and every round removes a constant fraction of the bands themselves, not just of the rows. The Fibonacci splice shows the logarithm is needed in general. Is its necessity confined to inputs where n/D is large and the bands are long-lived?
2. **The fraction of bands retired.** Rows are removed with probability p, but a band dies only when all of its rows are gone or when it merges. With bands of width w, removal at rate p retires a band only with probability about p^w under independence. Real rounds remove whole atoms, though, so a band is retired when its few atoms go. Is the expected fraction of bands retired per round at least c·p/(mean atoms per band), so that W ≤ D·(mean atoms per band)/(c·p)? On text that quantity is about 2 atoms per band.
3. **Still open from 20:52:** is the combined emission state a finite transducer, and does the Green classification apply to it?
