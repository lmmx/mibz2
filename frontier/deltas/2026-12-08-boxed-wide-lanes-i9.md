claim: decoder-composition--boxed-wide-lanes-i9
by: claude-code
outcome: done
evidence: PR #2814 (registration, harness, queue row); i9 bundle boxed-wide-lanes/run-20261208T055708Z.tar.gz at evidence aeaef0ccdd45ef981728cd4ab5cd3469aef745af (sha256 154e8fa9cbb005ce41b11cb021a3aa3d85837cff1ab9342fa52596394b401469), pin e8fa7ad0463c3f2a5948492293f1bb96c6abd9fa; research/composition-probes/boxed-wide-lanes-i9/README.md; findings.tsv

**What was asked:** the narrower step #2787 left open: eight forward Open lanes on the shipped boxed slabs (no arena), screened on the i9 where the Open maps are L3-resident, with GO or STOP final only from the i9.
**What I found:** STOP on the i9 for both candidates. Whole decoder, Wikidata x4, one worker: eight lanes as the shipped loop (which rustc compiles rolled) 1.018 [1.010, 1.027]; with the per-lane step written out (straight-line, spilling) 1.011 [1.004, 1.017]. Ten workers 1.012 and 1.011 (intervals span 1); text guard 1.002 and 1.000; every output exact. The VM screens had pointed the same way (1.033 and 1.022).
**What changed:** research record only on master (registration, harness, scorer tests, VM screens, i9 rows and summary, findings, dead-ends row); queue row removed. The open-lanes8 and open-lanes-unrolled features stay at the pin on claude/project-thread-ghbm17 and never reach master.
**What's next:** nothing on this lane structure. A distinct question, not a rescue: compose #2787's constant-offset arena addressing with the shipped emission and price it on the i9.
**Caveats:** whole-decoder wall only; no walk-only i9 cell. Two candidates against one base at unadjusted intervals (irrelevant to a STOP that holds for each arm).
**Incidents:** none
**Utility:** 2 | closes K = 8 on the shipped lane structure on the target machine, and separates the codegen question (rolled against straight-line) from the lane question.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** finding that rustc had quietly rolled the eight-lane loop the four-lane one unrolls.
