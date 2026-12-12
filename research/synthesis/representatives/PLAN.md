# A register interpretable in two ways

12 December 2026 · [D on delivery](https://github.com/lmmx/mibz2/commit/0e6dac5cc) · [III on checking](https://github.com/lmmx/mibz2/commit/b030ff7c4) · [Motivation](../REASSESSMENT.md)

Reverse the preference for compactness. Try to make an ordinary 128-bit load, two carryless multiplies and XORs evaluate an actual **spelling instruction** under a second interpretation. No data dependency on the source bytes of the call. The register should support both interpretations unchanged, even when the literal content has no repetitions. Can this close checking at the point when the order is discovered, with only a small future program and no second walk?

Let P be x^32 + 04c11db7, X=x^8 and f(w) the polynomial with the bytes of w as coefficients, first byte highest, modulo P. The polynomial for empty is zero. Pick any word w, possibly empty. The register carries one call to w followed by r arbitrary literal bytes u, 0..8. Store u in the low limb padded with zeros on the right. In the high limb put a 64-bit representative h of f(w). There are 32 *free* bits of metadata. For arbitrary M store M x^32 + (f(w) XOR (M x^32 mod P)). In particular M can name w and carry its length and r. Changing r only XORs one of nine fixed null vectors. The unmodified register Y satisfies

    Y = f(wu) X^(8−r) mod P.

Let the pre-complement true check after this packet be V. Carry X^(4−r) V. At the next packet use

    carry' = X^(len(w') + r) carry + Y'.

Begin with r=4 and the ordinary all-one seed. Finish by multiplying by X^(r−4), allowed since X is a unit. This *moves the variable distance* away from the current literal field and makes a precomputed high limb valid regardless of literal suffix. Validate the update using the complete register and a table of two powers. An operation at the caller reads M and the actual literal bytes, executing the donor and up to eight literals. It can ignore the 32 correction bits. The literals are already produced.

Check arbitrary packet boundaries, long words, zero lengths, tails, hostile contents, order and real [edited words](../diagonal/SEAMS.md). Count visits, register instructions, paid dictionary construction, correction code, bytes held pending and final caller actions. Compare an implementation with ordinary checking of spelled bytes, pure ID loans, and a smaller alternative. Treat supplied order separately from the price of creating it. If the same operation cannot buy both useful effects cheaply, look for a better choice of quotient, packet or producer. The first application is the separation of decisions from bytes, not a claim of 10 GB/s.
