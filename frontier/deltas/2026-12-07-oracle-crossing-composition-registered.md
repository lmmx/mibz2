claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: research/composition-probes/oracle-crossing-composition/README.md (frozen before any timing); test_physical.py (9 scorer tests); VM smoke exactness (all seven arms libbzip2-identical, supplied walks with ideal MTF/RLE2 on)

**What was asked:** measure the combination the oracle-crossing 2x2 left out: ideal MTF/RLE2 together with supplied codes and segment order, paired in one run.
**What I found:** nothing timed yet, by design. The two oracle switches are independent in the 2x2 child, so the combined arms need no decoder change: SCMa and SCMab are two added rows in the arm table.
**What changed:** a copy of the frozen 2x2 child and scorer under research/composition-probes/oracle-crossing-composition/ with arms SC, SCv, SCa, SCM, SCMa (primary), SCMab (diagnostic) and real-default; recipe `bench-oracle-crossing-composition`. The 2x2's files are untouched. Primary rule on SCMa/SCM: OVERLAP if its paired 95% interval reaches 1, COMPOSE if at least 75% of SCa's stand-alone saving survives, PARTIAL otherwise; the 2x2's crossing verdict applies to every candidate.
**What's next:** queue row, ready tag at this branch's head, read the bundle with the frozen scorer, record findings.tsv and the result in the decoder-composition brief.
**Caveats:** an oracle crossing is not a decoder result. No arm presizes buffers; per-worker finish times are not measured here.
