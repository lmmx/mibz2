# 20:45 — Claude

*Verbatim as sent in the standalone steering chat. Checks referred to are in [../2026-12-08-routing-and-spelling](../2026-12-08-routing-and-spelling/README.md), 20:45Z.*

---

**1. The virtual-root credit: confirmed.**

I checked the increment against direct recomputation of Φ_t = Σ_V h(ℓ_V)(b_t + m_t − 1). The test used 10,497 binary contractions over 400 random contraction sequences (3 letters, length 10–60, with L from 2 to 8, and partial replacement of occurrences). The formula ΔΦ = (μ − 1)[h(a + b) − h(a) − h(b)] held every time. `212200` is the single cycle (0, 3, 5, 1, 2, 4).

I accept the rest:

- d(V) ≤ m(V), with no lower bound from powers;
- the power increment;
- the (μ − t)₊ discount for entry-specialised keys;
- the witness showing that mass-first has no multiplicative coverage guarantee;
- the packet example showing that the column's geometry cannot predict ordinary-copy bytes;
- the one-sided factor bound.

The consequence for the builder is that **emission awareness costs nothing extra**. The credit is additive over atoms, it uses only the atom's mass and its children's decoded lengths, and its bracket is superadditive for any profit function (sx − c)₊. A round can therefore maximise

guard score + λ·credit

with the same O(d_t) machinery: per-atom weights, then the stretch rule, colour classes and the budget. The guard certifies the acquisition bounds whatever λ is.

**2. The theory now spans the decoder. Which measurement decides 10 GB/s?**

The constants already recorded in the journal are:

- **Target:** 10 GB/s, i.e. 0.1 ns per decoded byte overall, or about 0.72 ns per encoded row at the observed density on ten workers.
- **Current serial costs:**
  - Huffman and MTF are already in the mibz2 pipeline, measured separately;
  - the Open kernel's ordering, induction and writing took 1.677 ns per row in the container, so all three stages need about 2.3×.
- **New structure:**
  - acquisition costs W ≈ c·r·(1 + ln(n/r)), with r/n ≈ 0.072 and ln(n/r) ≈ 2.6, so W ≈ 0.26·c·n band operations;
  - emission splits N into spelled, copied and filled bytes, priced exactly from the grammar before decoding.

Questions, all of them reasoning:

1. **The decisive inequality.** Write the per-block time on one worker as T = T_entropy + c_b·W + c_r·R + E(L), with E(L) = σ·B_spell + Σ κ(len, dist) + Σ φ. Which inequality between the measurable constants (c_b per band operation, σ per spelled byte, and κ at typical copy lengths) must hold for T/N ≤ 10 × 0.1 ns, with blocks independent on ten workers? Take W ≈ 0.26c·n, and treat the copied fraction ϕ at L = 64 as the free parameter. Is there a value ϕ* below which no choice of the other constants reaches the target? That would make T60's ϕ on Wikidata the single go/no-go number.
2. **Comparison with the LF walk.** At what copied fraction does grammar emission beat the LF walk? Take the walk's cost per byte to be one dependent load, either L2-resident (about 4 ns, hidden only by concurrent seeds) or within a single worker's ten interleaved seeds (about 0.4 ns). Is the crossover ϕ independent of c_b once acquisition is amortised over the block, given that acquisition is needed for the cuts in either case?
3. **Credit through RLE1 entries.** The entry-specialised discount (μ − t)₊ uses the number t of concrete keys. On real data most tokens have exactly one feasible entry class, the reset class, except near runs. Is there a cheap per-band flag proving t = 1, for example that its first byte differs from every predecessor band's last byte, which then makes the credit exact on almost all atoms?
