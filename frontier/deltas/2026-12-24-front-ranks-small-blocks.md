claim: decoder-composition--program-retained-ranks
by: decoder-composition--program-retained-ranks
outcome: partial
evidence: review 6495633106; research/composition-probes/program-retained-ranks/README.md (Small blocks), results/small-blocks-vm.txt, results/b5-checks.txt

# front-ranks lost on small blocks, unseen by every recipe; repaired, and measured from now on

- **Found by the independent review** of 9ffaf980. A block's own length holds too few chunks for 256 queues, so at `bzip2 -1` and `-2` most blocks ran out, and were done twice: 1.049 and 1.145 of the base's time on a VM. Every corpus in the recipes has 900 kB blocks.
- **Repair.** Room for one part-filled chunk a byte (512 KiB a worker), and a strip list sized by the block's bound, not its symbols. The first alone failed my rule at `-4`: reallocating that list cost page faults that ate the gain. Both together: 0.684, 0.686, 0.878 and 0.910 at `-1` to `-4`, x1 level.
- **Recipe, before any data.** Small-block Wikidata at three levels; `text` and `runs` decide in the aligned build too; exempt guards over the limit are printed.

**Lesson.** A front whose buffer scales with the block needs a small-block input in its first screen.

**Next.** Re-review of the repair and the recipe at the new head, then the i9 run.

incidents: none
