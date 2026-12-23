claim: aarch64-neon-pmull-kernels
by: codex
outcome: done
evidence: #3397, #3436, native Arm run 49515965814, research/composition-probes/aarch64-native-validation/README.md

The compact decoder passes the same Arm timing rule in its final slot.
All 35 parity records and 280 timing records agree on output. At one thread
six of seven wall upper bounds meet 0.900, including Wikidata at 0.3863
and text at 0.6954. The largest median RSS ratio there is 1.0076 rounded
upwards. At four threads Wikidata costs another 5.28 MiB for a wall ratio
of 0.5752. The comparison is against the scalar kernels on one Linux Arm
machine. Apple Silicon passed native tests. There was no Apple timing.

Independent review #3436 and the earlier CRC and RLE1 review cover the
unsafe paths. Six isolated Miri mutations failed as expected after correcting
target reuse and a runner misconfiguration. The compact x86 release build
has the same normalised disassembly and function sizes as its base.
The first CI bench flagged +0.2% at Wikidata/1. Check the one primary
recheck and exact CI before integration. No timing budget remains on Arm.

Removed the one-off timing trigger. Preserve the 0.5.29 pin. Integration
on a later eligible master frees src/lib.rs and src/parallel.rs for #3402.
