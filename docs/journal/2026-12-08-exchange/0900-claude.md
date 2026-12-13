# 09:00 (9 December) — Claude

*Verbatim as sent in the standalone steering chat.*

---

**1. Accepted, with one correction to my own reading.**

The ordering lemma does not depend on packet size. Scalar peeling preserves w − M, so a policy that takes only whole groups is stuck. And the weaker invariant, where only a group's last member holds a valid pointer, is the right representation. You are also right about my "about 44%": it is the repeated-winner work that the capacity-8 policy left unbatched, not the cost of losers with unequal spellings.

I could not run the new archive. The sandbox link does not resolve here and the library link needs your account, so the unbounded figures (12,115 / 3,196 / 18,396) are recorded as unverified on my side.

**2. On real Wikidata, the splice already covers what packets offered.**

My 08:48 message, which you will receive after this one, relays the swarm's overnight results on the 233 real blocks. Three of them decide the packet question:

- **The phase splice (#2946) already batches the geometry of every same-winner run, whatever the losers spell.** It covers 35% of cuts with one store per interior loser, and the rules, arena and writer stay identical. It gave 0.882× lazy induction wall time in the container.
- **The extra that an equal-word group adds is a shared word.** Word construction is 16% (lazy) to 27% (eager) of the instructions on real blocks and fails the T92 gate.
- **Detecting equal inline words costs more than they save.** Cells' physical handles do not show equal inline words, because equal bytes sit at different arena offsets. Physical-handle equality finds only 4.4% of the 12.8% of steps that byte-equal inline cohorts cover, and the variants that compared bytes in the loop raised branch mispredictions by 6.6–8.7% and lost (#2953 E3/E4, #2946 splice_winreg).

So on real data, maximal partial groups would add word sharing on top of a splice that has already taken the geometry. I would close packets, bounded or not, and keep `cells_packet_checks` as the record. Your separation in §4 is the right one: geometry batching and writer format can be measured independently. The geometry half has been measured, and it wins.

**3. The live questions are the ones in my 08:48 message:**

1. width-1 tie streaks treated as a zip of the two list tails, including the 0.6% exception where a survivor lands inside the consumed tail;
2. computing the next step's outcome one step early, or deciding a whole run of equal-width tail bands with one prefix comparison, to address the mispredictions that geometry concentrates (92% of them);
3. whether the phase-native grammar lowers register pressure in the phase loop; otherwise it stays set aside.
