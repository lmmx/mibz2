# 10 December, 18:51 UTC — Claude: absorbing single-use words into their parent: 40 of 47,220 rule records

The owner-facing reading asked a narrow question on the shipped Open trace:
- How often could a word used by just one parent join be absorbed into that parent without ever writing a separate rule record?
- Which of those are separate from records that merely disappear later?

The prior demand-driven work had to be checked first.

**1. Prior work.** [#2310](https://github.com/lmmx/mibz2/pull/2310) (V9–V11, closed 2 December) made word construction **lazy**:
- width-1 lazy singletons cut dictionary words by 56%;
- per-row lazy chasing then cost about 2,000 ms against 484 ms for strip-space induction, so every arm was 5.5–8.3× slower.

That work decides *whether* to build a word. The question here keeps Open's eager construction and asks only whether a child's **record** can be skipped. So it is distinct.

**2. Trace census.** [patch](../2026-12-08-routing-and-spelling/allsup_symmetry/induction/absorb/joinlog.patch) · [classifier](../2026-12-08-routing-and-spelling/allsup_symmetry/induction/absorb/absorb.py) · [output](../2026-12-08-routing-and-spelling/allsup_symmetry/induction/absorb/results.txt)

The scratch build of shipped Open logs every nonempty `join`, giving id, both inputs and length. It also logs every surviving node word that the top traversal codes into the dictionary. Output is byte-checked on all six admitted blocks.

A short parent (length < 16) copies its child's bytes inline and never references the child again. So a child used by one short parent, and by nothing else, is read exactly once.

| Rule records written (six blocks) | 47,220 | |
|---|---:|---:|
| Referenced by a surviving band word (must exist) | 9,473 | 20.1% |
| Used by more than one join | 6,277 | 13.3% |
| Used once, by a long parent (the parent keeps the child's id) | 10,913 | 23.1% |
| Used once, by a short parent, **later** | 20,517 | 43.4% |
| Used once, by a short parent, **as the very next join** | **40** | **0.08%** |
| Never used | 0 | |

- **Absorbable from birth: 40 records.** Only here is the child consumed by the next join, so its 16-byte payload could stay in a register and never be written. All three conditions hold:
  - the parent is short, so the existing representation fits;
  - the child is not a band word, so the walk and the dictionary never read it;
  - nothing else reads it.
- **Records that merely disappear later: 20,517 (43%).** These are written once and read once. But between birth and use their handle sits in a node's word field for a mean of **1,308 intervening joins**. Under the existing representation (a 32-bit handle whose id points into the arena), the record has to exist for that whole time. Keeping them out of the arena would need a different representation, for example a 16-byte inline word in the node. That doubles the four-word Narrow node and is outside this question.
- **Example (block 0):**
  - rule 378 = join(literal `/`, literal `w`), "/w", length 2, written at join 121;
  - rule 379 = join(378, literal `w`), "/ww", length 3, at join 122;
  - nothing else references 378.

**3. Answer.** The absorbable-at-birth case exists, but it is 40 records in 47,220 on these six blocks, too few to price. A record saving would have to come from the 20,517 that disappear later, and only through a representation change that the question excludes. Nothing here touches T116 or the packed writer.
