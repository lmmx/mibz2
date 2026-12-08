claim: decoder-composition--oracle-crossing-composition
by: claude-code
outcome: partial
evidence: evidence branch oracle-crossing-composition/run-20261207T000427Z.tar.gz (sha256 0595dab4…16e3, pin dddc5807, 7 December 00:04-00:09Z); research/composition-probes/oracle-crossing-composition/findings.tsv; the frozen scorer reproduces outcome.txt

**What was asked:** with scanning and construction ideal, do supplied codes and segment order still save time on top of ideal MTF/RLE2, and does the pair cross 83.88 ms?
**What I found:** VALID, OVERLAP, nothing crosses. SCM 88.89 ms; SCMa 113.14 ms, slower than SCM by a paired ratio of 1.213 [1.132, 1.300]. Supplied codes and order, which save 10.8 ms alone (SCa 97.05 ms against SC 107.88 ms), cost 24.2 ms once MTF/RLE2 is ideal. Spans on top (SCMab) are slower again, 119.30 ms. Three features of the rows locate the loss without explaining it:
- SCMa is bimodal: 2 of 12 rounds at 85.7 and 87.9 ms, as fast as SCM; 9 at 108-118 ms. Neither round position nor package temperature separates them.
- The fixed 425 MB edge-scratch copy, identical work in every arm, slows from 46 ms summed (SC, SCM) to 64 (SCa), 96 (SCMa) and 101 (SCMab), and within SCMa tracks the wall (74-77 ms in the fast rounds, 92-110 in the slow). That is the signature of memory-bandwidth contention.
- The wall does not follow summed walk time: SCMab has the fastest walk of all (361 ms) and the slowest oracle wall; SCMa's walk (519 ms) loses SCa's saving (394 ms).
**What changed:** findings.tsv and this delta; no decoder or registration change.
**What's next:** a supplied-information oracle reads a resident store (codes about 106 MB, ideal MTF/RLE2 its own), so in combination it is not free; the oracles' own memory traffic is a candidate confound beside contention between real stages. Separating them needs per-worker finish times and memory traffic per arm (for example uncore or IMC counters), not another wall-clock arm. The spans arm is M2's oracle side and loses here too, so M2's paid test gains no support from this run.
**Caveats:** the PR (#2621, stacked on #2611) ran no CI; src is byte-identical to 8133626c, whose rust and Miri jobs passed, and every timed child checked libbzip2-identical output. An oracle result is not a decoder result in either direction.
