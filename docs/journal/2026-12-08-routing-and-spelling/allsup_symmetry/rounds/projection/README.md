# Projection and pairing do not commute

Use zero-based row numbers. Let R be the increasing list of retained rows, f the first return of Ψ to R in retained ranks, and h the complete emitted-word code including the final byte. Ignore anchor splits for the moment. The [gap catalogue](../../../../2026-12-08-exchange/2026-12-10-gap-catalogue-chatgpt.md) has the partial arrow g(i) = f(i) precisely when h(i) = h(i+1) and f(i+1) = f(i)+1.

**Exact relationship on one graph.** Represent a fixed matching of adjacent retained rows by the lower ranks M of its pairs. Its intact arrows under code equality are exactly

    i → g(i) for i in M with g(i) defined and g(i) in M.

The forward implication uses equal codes, increasing consecutive images and the destination pair. In reverse those three tests give precisely a transported pair. For the hybrid's matching inside constant-code translation strips, the source test is automatic on selected pairs. M cannot contain consecutive indices. Consequently, a selected path can start and stop inside an old catalogue path. Compute the intersection before contracting paths or keep the internal positions needed to split them. The aggregate length and landing alone do not perform that split. Primary or other anchor cuts are additional. Equal words alone can accept more than code equality when duplicate codes exist.

**Projection of full rows.** Suppose two adjacent retained starting rows follow a chain of intact full-row arrows until both first return simultaneously to R. Each step emits the same letter and maintains adjacency, so the accumulated words agree and the landing ranks are consecutive. This gives a catalogue arrow if the two codes agree. There is no guarantee of a complete chain up to that common return. A transported pair can be intact for one step yet enter unretained rows and break there. Conversely, deleting rows can create adjacency.

A sharper converse locates that gain. Along any catalogue arrow the two raw rows emit the same word. At each byte their current positions are in one F bucket. Stable Ψ is strictly increasing throughout that bucket, so the positive integer distance between the rows cannot shrink at this step. If the final images are adjacent in raw coordinates, every earlier distance must therefore equal one. This recovers a full chain of unphased adjacent arrows. Every geometric gain from projection must end across a raw gap. Matching membership still has to be checked separately.

[check.cpp](check.cpp) uses the actual depth-one wide phases and stable tie order from weave.cpp. It checks the primary cycle length, reconstructs every byte and calculates the projected arrows directly at LIMIT 16. The alphabet is a < b. These are finite witnesses for the retention rule, independent of any decoder fallback on tiny blocks. Every positive catalogue test in the examples uses a single literal, so code equality is unambiguous.

* **Lost upon projection.** L = ba²ba¹⁷, primary 0. R = [0,1,2,3]. The selected pair {2,3} maps intact to {4,5} in the thick run. On return, row 2 has emitted a⁹b and row 3 has emitted a⁸b. Gap 2 is absent. The full arrow exists but cannot stand for a full return.
* **Created adjacency.** L = ba¹⁷ba³, primary 19. R = [0,18,19,20,21]. Rows 20 and 21 emit b and land on 0 and 18. Thus retained gap 3 maps to gap 0. In full coordinates those images cannot form an adjacent pair. This is a new candidate, subject to selection.
* **Split without any projection.** L = b³a⁴, primary 6. All rows survive, Ψ shifts by three modulo seven, and the chosen M is {0,2,4}. The catalogue path 4 → 0 → 3 retains only its first arrow. Gap 3 would cross the strip boundary between rows 3 and 4. The primary is outside these gaps.
* **Impossible even with arbitrary phases.** L = ba⁴, primary 4. Gap 0 maps to gap 1. Keeping the arrow would pair row 1 twice. No matching of adjacent ranks can keep it.

From this directory, run

```sh
work="$(mktemp -d)"
g++ -O2 -std=c++17 check.cpp -o "$work/projection"
"$work/projection"
```
