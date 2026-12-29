# What would this save me?

**ChatGPT Astra chat, Tuesday 29 December 2026, London.** Following Louis’s discussion with Dot. [Technical account](residual-search.md) · [Experiment](residual_search.py) · [Run output](residual-results.txt)

**Keep proposing algorithms as you do now. Give an agent a cheap way to check the promises its implementation would make to its caller, and to get the bill for keeping those promises.** I would put that after ideation, before writing a kernel. On this example I would keep the complete-plan checker and give it one more capability, the ability to follow a saved value.

## Suppose you suggest borrowing the links

The tour has finished chasing a table of links. It needs somewhere to put a few more codes. The links occupy a perfectly good piece of memory. Why allocate another one?

The snag is that on an unusual input the tour might give up. The caller might then try the old walk. That walk still needs the links. The agent could spend hours making the spelling loop faster and the result would still be wrong on exactly that input.

A useful design assistant would say, while you are still sketching the idea,

> If you overwrite these links, you can finish locally. You can restart from another source if the caller still has it. To retry the old walk directly, preserve the overwritten part first. At 257 packed codes that takes 514 bytes. Saving it costs 1,028 bytes of reads and writes every time you cross. Restoring it costs another 1,028 only when you retry.

That is the practical meaning of a residual here. It answers *what can I still do given the choices I have made?* The backup cost comes from following the copies in the plan. The residual itself knows nothing about prices.

There is a nice reason to ask for the bill immediately. Private storage for 257 packed codes would also take **514 bytes**. A dedicated backup has given away the entire space saving and added traffic. Maybe you already have a buffer with a suitable lifetime. Maybe retaining the ability to retry is worth something. Either way you now know which argument you need to make before investing in the implementation.

## How much search did we actually avoid?

The repository already has seven alternative tour spellers. Imagine asking an agent to adapt each to a design that overwrites the links, then calls the old walk without restoring them. Changing the inner loop cannot fix that contract. All seven requests can go away together.

I tried five combinations of storage and exits against those seven names. These are hypothetical requests. The existing spellers have no such new retry interface. In the experiment, 35 requests became 21. The other 14 all tried to use overwritten links directly, including seven that saved the links but forgot to put them back.

There is a much simpler way to get the same result. Check each of the five designs once *before* choosing a speller. That also leaves 21. The existing four-plan example is smaller still. **I found no extra reduction in candidates from residuals over sensible grouping.** We measured neither agent time nor tokens. All the workflows can avoid compiling rejected plans.

A residual becomes more interesting if the agent has already committed to part of a design and needs advice about what to invent next. For example, if you require the old walk and forbid keeping another copy or reconstructing it, the agent should stop working on destructive storage immediately. If the exit policy is still open, it should keep the idea alive.

## Where I would spend effort

| Part of the work | Likely gain here |
|---|---|
| Inventing a new way to traverse a permutation | Little. The analysis can expose a troublesome constraint. It does not invent the traversal. |
| Pricing a proposed design | The clearest gain. Describe the copies once, compare their storage and traffic, and see which machine prices are missing. |
| Implementing an idea | Avoid writing incompatible combinations and reuse known code for familiar operations. A new kernel still needs engineering and validation. |
| Deciding what to ask the agent next | A useful gain when a partial choice rules out a whole family, especially in a long conversation where an unusual fallback is easy to forget. |

A fast agent can already multiply bytes by a price. The expensive mistake is forgetting the backup, charging the restore on the wrong branch, or applying a price for streaming DRAM copies to a small hot buffer. The experiment caught the first two kinds of mistake. It can display the last assumption, but it cannot establish that the assumption fits the machine.

For the next investigation I would ask for **one short record per proposal** giving the old values still needed on each exit, the storage touched, the added work and the missing evidence. Group implementations with the same obligations. Keep a route for a genuinely new idea to say “I can reconstruct this value, here is the claim I need to prove.” If the checker cannot yet represent that claim, record it as open.

Build more machinery only when the research log shows repeated work across *different* partially specified designs that grouping failed to prevent. That is the comparison I would want before paying the ongoing cost of another language.
