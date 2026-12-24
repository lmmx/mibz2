claim: decoder-composition--selector-shuffle-front
by: claude-code
outcome: done
evidence: [README, frozen contract, raw results and the working patch](../../research/composition-probes/selector-shuffle-front/README.md)

bzip2's selectors are a unary move-to-front stream over six groups, so an
8-bit prefix is one fixed permutation of the list plus the runs it opens. One
byte shuffle a step reads them at half the shipped reader's time, with no
data-dependent branch, exact on every block, cut and corruption tried.

STOP for adoption. Inside the library the Wikidata scan is 1.0% shorter, and
1.2 to 1.7% with the header and table construction built for AVX2, against a
frozen 2% bar. One-thread Wikidata decode is unchanged. No `src/` change, no
workstation request. The patch is kept for a scanner change that already
carries new vector code.
