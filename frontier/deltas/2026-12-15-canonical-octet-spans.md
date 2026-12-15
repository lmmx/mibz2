claim: decoder-composition--canonical-octet-spans
by: codex
outcome: done
evidence: [paid builds 68cf4a94](https://github.com/lmmx/mibz2/tree/68cf4a946802e1969eeaccfbb0b0cab8ac5dcf8c/research/composition-probes/canonical-octet-spans), [working decoder and proof](../../research/composition-probes/canonical-octet-spans/README.md), [full rows](../../research/composition-probes/canonical-octet-spans/data/reader/rows.tsv)

Compute the length of eight adjacent seven-bit codes before loading any
letters. Certify one interval of ordinary entries from the actual Huffman
LUT. Subtract a repeated lower bound and add a repeated complementary
upper bound. Incoming carry or borrow can stop a span early, never hide
a violation. Retire the proven prefix and take the real next step.

Held-out compact scan CPU on random .657 [.626,.689] against stock.
Public streaming decoder, Xeon 8573C VM, 24 paired rounds, default release
builds at 0f3763b5. At 1T and 4T respectively on random the combined
reader took .519 [.488,.551] and .619 [.562,.683] of shipped wall time.
Relative to #3527 alone .846 [.796,.900] and .809 [.728,.898] with CPU
.859 and .883. Combined advance rule passed. Separate mask/stock
.911 [.868,.956] and .904 [.834,.981] missed the .95 upper-bound rule.
No resolved incremental gain on records. Its 1T point was 5% adverse.
Text both/stock points +6% and +7%, unresolved. Wikidata unresolved.

33,600 direct trials, 3,462 public differential cases across four binaries,
32 full SHA-256 preflights and 768 measured decodes. Machine policy
asserted on 5-visible/4-quota VM. Both full suites passed on CPUs 0–3.
New scanner code uses safe Rust. Keep the four-arm crossed experiment
as a transfer candidate pending #3527's own independent review and i9
readback. No production, adoption, queue or release action.
