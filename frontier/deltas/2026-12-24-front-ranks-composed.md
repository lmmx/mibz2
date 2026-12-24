claim: decoder-composition--program-retained-ranks
by: decoder-composition--program-retained-ranks
outcome: continued
evidence: research/composition-probes/program-retained-ranks/README.md (Composition), results/compose-vm-1.txt, results/guards-instructions.txt, results/b5-checks.txt

# front-ranks composed with #3628 and #3925, and put forward as a default

- **Overlap.** #3925 (M1), #3936 (arm R) and #3940 (`program-ranks`) supply one table, `ret_start`. It is one gain of about 2%, and `front-ranks` already contains it. #3925's M2 has no records left to check on this route.
- **#3925's M3**, AVX2 wiring for a Program's bands, was the only separate part. On top of `front-ranks` it removes 0.4% of instructions and 2.7% of mispredicted branches, and no whole call shows it (0.991 to 1.004, every interval including 1). By the frozen rule it is left out and stays with #3925.
- **With #3628**, `front-ranks` takes 0.941 [0.922, 0.961] of the time on 1,832 distinct blocks (1.4 GB out) and 0.915 to 0.919 on Wikidata x1 and a held-out chunk. VM, 4 workers.
- **The two guards over the limit** on the i9 (`records` 1.019, `random` 1.020, aligned build only) run the same instructions with and without the feature, to within 0.02%. There is nothing in the front to repair.
- **B5 evidence that was missing:** the front's AVX2 loop runs under Miri, in CI too; 4,800 damaged files under AddressSanitizer; twelve hand mutants, one of which showed that no test covered strips adding up to 2^32 rows. The code was right; it has a test now.

**Next.** Merge #3628 into the branch once it lands; independent review of that head (B5 for `src/runs/ranks.rs`, and the registration in `adopt/`); then `front-ranks-adopt-i9-queue` (#3966).

incidents: none
