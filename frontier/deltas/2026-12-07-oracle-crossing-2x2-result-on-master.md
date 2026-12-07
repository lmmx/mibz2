claim: decoder-composition--oracle-crossing-2x2
by: claude-code
outcome: done
evidence: research/composition-probes/oracle-crossing-2x2/ (README, findings.tsv, score JSON from PR #2611 head 2f7e3645); receipts/bench-oracle-crossing-2x2/20261206T231241Z-8133626c253d/ on the evidence branch

**What was asked:** clear the CODE RED obstruction on PR #2611 ("claim not on master; reconcile registration and PR lineage"). The investigation was finished and read back, its lease released, and its result already summarised in the decoder-composition brief (lead 1), but the PR stayed open with a failing build, a day behind master, and no live reservation.
**What changed:** the investigation is re-held for its disposition only. Its frozen registration, readback, findings and scored JSON land on master byte-identical to #2611's head, with the two original deltas, plus a closing "Where the code is" section, following the precedent of `oracle-crossing-composition` (#2621 superseded by its record). The `ideal-crossing` feature and the probe's child, runner, scorer and tests stay on branch `research/oracle-crossing-2x2`: master has since restructured `src/open`, and the composition follow-ups are stacked on that branch. #2611 is closed as superseded; nothing is deleted.
**Not changed:** no decoder code, verdict or gate. The `bench-oracle-crossing-2x2` row in `bench/workstation-queue.txt`, which the readback delta describes as retired, is left on master: the queue file is protected (RULES D), and the row is already evidenced, so it creates no runnable supply.
**What's next:** nothing for this investigation. Whether the `ideal-crossing` feature should ever reach master is a question for whoever next needs it on current `src/open`.
**Caveats:** records only; the frozen scorer was not re-run here.
**Incidents:** none new.
**Utility:** 1 | removes one CODE RED entry and puts a read result's registration where readers find it.
