claim: decoder-composition--program-retained-ranks
by: decoder-composition--program-retained-ranks
outcome: partial
evidence: review 6497387368; research/composition-probes/program-retained-ranks/README.md (Blocks of very many strips), results/many-strips-vm.txt, results/b5-checks.txt

# The acceptance recipe would have hung on its one attempt

- **The hang.** `run.sh` sends its output through `exec > >(tee ...)` and then had a bare `wait`, which in bash 5.2 also waits for that `tee`. It never returned. `validate` exits earlier, so CI and two readings passed it. The recipe now waits by pid, and has been run from start to verdict and bundle on a VM at a small round count.
- **The scorer.** A large gain on the small-block cells could excuse a `text` loss. They now count as losses only.
- **Blocks of very many strips** were read by the front and then always refused, up to 14% slower on made-up log lines. They are declined from the bitmaps: about 4% is left. Three limits of my own rule are missed and stated in the README.
- **The same mistake twice.** The placement diagnostic for `random` also hid a failed background build behind a bare `wait`, and measured nothing the first time.

**Lesson.** A recipe is ready when it has run to its bundle, not when `validate` passes.

**Next.** Re-review at the new head, then the i9 run. CI's loss on `random` stays open before merge.

incidents: none
