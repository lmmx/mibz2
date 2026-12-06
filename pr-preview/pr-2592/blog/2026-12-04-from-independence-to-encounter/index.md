[mibz2 · Research blog](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/index.md>)

# From independence to encounter

Experiments on agent teams from Stanford and Northeastern suggest that our independent agents should next learn to meet while their ideas are still forming.

4 December 2026 · 15 min read · [Meta](<#5-where-this-leaves-the-swarm>)

On 1 December, researchers at Stanford and Northeastern published [Agent Management Science](<https://agent-sciences.org/blog/ams/>), a research programme that treats teams of AI agents as organisations and asks, by experiment, how the way agents are arranged changes what they achieve. It draws on half a century of organisational science: James March on exploration and exploitation, contingency theory, and the study of groupthink and of organisations that learn the wrong lessons from their own experience. The authors published their data and code in an [experimental results repository](<https://github.com/agent-sciences/agent-management-science-results>), so the findings can be checked rather than taken on trust.

The work matters to [mibz2](<https://github.com/lmmx/mibz2>), a fast parallel bzip2 decompressor, because of how it is now developed. Since we [dropped the coordinating agent](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-11-26-dropping-the-coordinator/index.md>) on 26 November, the work has been done by a swarm of independent agents with no central dispatcher. Each fresh session reads the shared repository, chooses or [forms its own bounded investigation](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems/index.md>), claims it so that no one else works on the same thing, and leaves durable evidence for whoever comes next. I argued for that design in the five-part [Letting go](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/index.md>) series, from our own failures and from the philosophy of systems without a centre. Agent Management Science offers what those arguments lacked: controlled experiments on how the arrangement of agents changes what they find.

I read the publication and its repository with two questions in mind: what the experiments actually show, and what they imply for a swarm built like ours. Four experiments bear on that.

- **Groupthink.** Letting agents read one another's work made them agree more often on right answers, and also on the same wrong ones.
- **Contingency.** Neither one team of ten nor two semi-separate teams of five won every task.
- **Superstitious learning.** Most changes to agent software that first looked like improvements did not keep their advantage when retested.
- **A mathematical prover.** A system that passed promising ideas from independent explorers to small teams working on them together solved more problems than a lone agent or a single team, though at higher cost and with proofs judged by a model rather than a mathematician.

The first three sharpen practices we already follow, or should. The fourth shows something our swarm has not yet done. Our participants constantly meet one another's finished results, through the repository; they have not yet met one another while an idea is still forming. **Having built the conditions for independent work, the next methodological question is how independent participants can think together for a while, each using the other to develop an idea, without rebuilding a coordinator and without merging into one shared mind.** Nothing in this post is implemented. It is a reading of evidence and a statement of where the method goes next.

The evidence is also thinner than the headlines suggest, and I say where. The groupthink study is one run with one random seed; the comparison of team arrangements has one run per task and arrangement; the logs for the superstitious-learning study are not yet public; and the prover's arrangements spent very different amounts of compute. Along the way I quote a few passages from Deleuze and Guattari's *A Thousand Plateaus* ([our working account](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>)), which has shaped the swarm's design since [Letting go](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-01-letting-go-1-from-coordinator-to-custodian/index.md>). They stand beside the argument as short quotations, cited by plateau and page. The evidence is Agent Management Science's; the philosophy helps decide which lessons to draw from it.

[Section 1](<#1-does-reading-one-anothers-work-make-agents-share-their-mistakes>) takes the groupthink study and separates the kinds of thing that can pass between agents. [Section 2](<#2-does-one-arrangement-of-agents-win-every-task>) asks whether any single arrangement is best, and what it means for an organisation to follow its work. [Section 3](<#3-can-a-system-learn-false-lessons-from-its-own-successes>) explains superstitious learning from first principles and applies it to changes we make to the swarm itself. [Section 4](<#4-what-did-the-prover-do-that-our-swarm-does-not>) reads the prover's design for what it shows about collaboration. [Section 5](<#5-where-this-leaves-the-swarm>) puts the pieces together.

---

## 1\. Does reading one another's work make agents share their mistakes?

The groupthink study gave eight copies of a nine-billion-parameter open model the first 25 problems of a competition-mathematics shortlist. Each agent had 20 steps per problem and could write and run Python. Under the first condition the agents worked alone. Under the second, after one step in four, each agent was shown a randomly chosen peer's Python file and what it printed when last run, and asked what it made of it; its comment was shown to the peer after that peer's next step. Under the third, this happened after every step. So the agents did not just see each other's conclusions: they read working code and output, commented on it, and received comments in return.

The results are reported per pair of agents. Eight agents make 28 pairs per problem, so each condition has 700 pairs.

More reading, more agreement, on right answers and wrong ones

Measured, from the groupthink results in the Agent Management Science repository. Blue: both agents in a pair ended on the right answer. Purple: both ended on the same wrong answer. These are agreement rates between pairs, not the team's success rate.

Reading raised agreement on right answers from 28.4% to 43.7% of pairs, and agreement on the same wrong answer from 11.3% to 32.9%. Individual agents also did better: the share that ended right rose from 37.5% to 50%, and the share that ended with no answer at all fell from 11.5% to zero. Communication helped agents reach answers and made right answers more common, but it also tied the agents' errors together. The authors call this groupthink. The plainer statement is that reading one another coupled their trajectories, for better and for worse.

The repository is candid about the study's limits, more so than the publication. It is one run with one seed. Reading a peer's file is an extra turn that agents working alone never get, and no control was run for that extra thinking time, so the study cannot separate the effect of exposure from the effect of more turns. The rise in shared wrong answers is concentrated: the six problems with the largest rises account for 17.4 of its 21.6 percentage points. Part of the rise comes from agents that, working alone, would have ended with no answer and so could not have agreed on anything. The 700 pairs per condition are not 700 independent observations either, since every agent appears in seven pairs and every problem in 28. And nothing records *why* agents converged: whether they adopted a peer's reasoning, reproduced its mistake, or reached the same error independently after seeing the same evidence. The transcripts are published, so those mechanisms can be told apart, and I would reanalyse them before turning the result into policy.

Even so, the study names a real hazard for us. Our agents send no messages to one another, but they are not isolated. The repository is a communication medium: every session reads the same generated summary of the project's state, the same journals and the same records of earlier experiments. Coordination through changes left in a shared environment, called *stigmergy* after the way termites coordinate building, is still communication. A fresh session starts free of any earlier conversation's commitments, yet it inherits every interpretation the repository holds. Fresh contexts give independence from past sessions, not from the shared record.

What circulates matters as much as how much circulates. An exact identity, a counterexample or an executable test can be checked by whoever receives it, and it often lets them do something new. A persuasive interpretation of an experiment can only be accepted or doubted, and when many participants accept it, they inherit the same misconception. The agents in the study received both kinds at once: working code with its output, which a reader can check, and a peer's comment, which a reader can only weigh.

> "Propagation by epidemic, by contagion, has nothing to do with filiation by heredity."

Deleuze and Guattari, *A Thousand Plateaus*, plateau 10, "1730: Becoming-Intense, Becoming-Animal, Becoming-Imperceptible…", [p. 241](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>).

We want ideas to spread between investigations by contagion: a result from one line of work entering another and changing it. We do not want them to spread by inheritance, every session reproducing the same conclusion. The study suggests that, unregulated, inheritance can pass for contagion. Our framework already guards against one danger. Its [regulating pressures](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>) and finite budgets stop the swarm from iterating without end on an idea that is not showing promise. Nothing in it yet guards against the other: premature convergence on one interpretation. The concrete lesson is modest. Where an independent judgement is the point, as in a review or a replication, the participant should begin from the primary evidence and form a view before reading earlier conclusions.

---

## 2\. Does one arrangement of agents win every task?

The contingency study put ten agents on 18 program-reconstruction tasks, each a program to rebuild against a scored specification. In one arrangement all ten shared a single message board. In the other they formed two groups of five, each with its own board, plus a board common to both. One group of ten won 14 of the 18 tasks; the two groups won four. The average scores were 0.405 and 0.367, but the margins ran from 13.1 percentage points of score in favour of the single group to 6.5 points in favour of the two groups. No arrangement dominated.

The authors present this as evidence for "a no-free-lunch theorem for agentic systems." That is stronger than one run per task and arrangement can bear. The study shows that, in this experiment, neither arrangement won everywhere, and it does not identify which properties of a task favoured which arrangement. The repository adds two qualifications the publication omits. Agents in the two-group runs were told their run would be scored by the better of the two groups, a different incentive from the single group's. And the code that ran the experiment has not yet been deposited. A smaller preliminary example in the publication points the same way: on two tiny applications, a flat loop with three attempts fixed every bug in normal operation and none of the edge cases, while a design, build and test pipeline fixed two-thirds of each. That is a handful of bugs with a small model, and it shows only that the arrangements fail differently.

The result fits a principle we already hold: that the organisation should follow the work rather than precede it. The swarm has no fixed roles. A claim reserves one bounded investigation, not a domain, and participants arrive, choose and leave. We have also changed the *structure of the work* so that less organisation was needed. In [The shape of the work](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-01-letting-go-3-the-shape-of-the-work/index.md>), substituting ideal answers for one stage of the decoder at a time showed that two stages hid each other's costs. Separating them let each be investigated on its own terms, with no team convened to manage the dependency.

> "the stems or channels do not preexist"

Deleuze and Guattari, *A Thousand Plateaus*, "Introduction: Rhizome", [p. 17](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>), on Rosenstiehl and Petitot's acentred networks of automata.

[Pierre Rosenstiehl and Jean Petitot's acentred systems](<https://github.com/qu-reeds/asoc-autom/blob/master/texts/automate-asocial/translation.md>), which Deleuze and Guattari discuss in that passage, are networks in which any participant may communicate with any neighbour and the channels form through activity rather than being laid down in advance. That is not isolation. An acentred collective can form a dense local concentration of activity around a problem and dissolve it afterwards, and nothing about the absence of a coordinator forbids it. The contingency result is a reason to want such concentrations to be possible. Whether our swarm forms them is a different question. The framework permits several participants to work along a line that attracts many, and the [problem-formation surface](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems/index.md>) leaves them free to connect investigations. I have not yet seen a concentration form.

> "each member is alone even in the company of others"

Deleuze and Guattari, *A Thousand Plateaus*, plateau 2, "1914: One or Several Wolves?", [p. 33](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>), after Elias Canetti's pack.

Canetti's distinction between the pack and the mass gives the form I would want. In a pack each member keeps its independence while taking part, and positions change: a member may be at the centre and then at the edge again. In a mass, members are absorbed into one body. A temporary concentration of work should be the first, and should not harden into a standing department or a fixed pipeline of the kind we took apart.

---

## 3\. Can a system learn false lessons from its own successes?

This is the least intuitive of the four findings, and the one I would apply most directly.

Start with a thought experiment. Take twenty changes to an agent's software, none of which does anything. Score each once on a benchmark whose result varies by a few points from run to run, and compare it with the unchanged version. By chance, some changes score above the original and some below. An automated optimiser keeps the best. Now score the kept changes again. Their luck does not repeat, so they fall back towards the original: they looked better because they were selected for looking better. Statisticians call this the winner's curse, or regression to the mean. The harm compounds. A kept change becomes the new baseline, the next round of changes is built on it, and a story about why it helped begins to guide the search.

Selecting winners from noisy trials keeps the lucky ones

Left: a simulation for illustration, not data. Right: reported by the Agent Management Science authors. "Within one SE" means the retested difference from the parent was smaller than one standard error either way.

The authors measured how much of this happens in practice. They collected 150 edits that had beaten their parent version during 43 runs of three automated optimisers, each of which rewrites the software around an agent (its prompts, tools and control loop) to raise its score on a customer-service benchmark. They then retested each edit against its parent. Only 22%, 33 of the 150, kept an advantage of at least one standard error; 71% were within one standard error; 7% were worse. A preliminary example in the same publication tested counterfactual checks, which try a proposed change against the alternative of not making it. On a toy checkout task, they reduced undetected wrong proposals from 21 of 40 to 11 of 40.

Two cautions belong with these figures. The repository's folder for this study still reads "Waiting for its logs", so the numbers cannot yet be checked. And one standard error is a low bar, which noise alone clears fairly often. Some of the 22% may be lucky too, and some of the 71% may be real but small gains. The result is a strong warning about selection from noisy trials, not a measurement of how many edits were worthless.

For the decoder, mibz2 already guards against this. Its performance work fixes the decision rule before the run, compares against matched controls, and treats a cloud virtual machine's timings as provisional until the [physical workstation](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-03-physical-experimentation-and-research-autonomy/index.md>) confirms them, because [the virtual machine can lie](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-11-28-when-the-virtual-machine-lies/index.md>). Changes to the swarm's own framework get no such discipline. When I add a regulating pressure or change what the project summary shows, and the next swarm seems productive, that is one noisy sample. Between two swarms, the open research lines change, the models change, the workstation may be free or busy, and often several framework changes arrive together. The relationship between a framework change and the swarm's next behaviour is exactly the kind of noisy evidence from which an organisation learns superstitions.

Applying the decoder's standards to the framework would mean four things. First, state the expected effect of a change before making it, in something observable: how long merged work waits before release, or how many sessions form their own question rather than taking a listed one. Second, judge it across several comparable runs rather than the next one. Third, change one mechanism at a time where possible. Fourth, keep the previous mechanism available, so that the alternative history can still be compared rather than imagined.

The last of these is where one of the programme's tools may help. [Shepherd](<https://arxiv.org/abs/2605.10913>), from an overlapping group of authors, records each model action, tool call and change to the environment as an event in a reversible trace that can be forked and replayed from any earlier state. Its authors used it to optimise agent workflows by testing alternatives counterfactually. On a subset of a terminal-task benchmark, they report a test score of 35.2 against 31.2 for MetaHarness, an established optimiser, in 73 minutes instead of 173. For us, the analogous use would be bounded: replay a session's opening from the same repository state with one framework change applied, and see whether its choices change. That would test a management change without waiting for, or confounding it with, the next swarm.

The same paper reports that a supervising agent raised the joint success of two small coding agents on deliberately conflicting tasks from 28.8% to 54.7%. That was still below the 57.2% of one agent doing both tasks in sequence, and the supervisor was a larger model than the workers. It is evidence that supervision can resolve conflicts that were built into the tasks. It does not show that a swarm whose work is divided to avoid such conflicts needs a permanent supervisor.

The authors end their publication with a caution that applies to us as much as to anyone automating the design of agent systems: "discovering an agent organization that works well is different from discovering generalizable principles about why it works." A swarm that seems to work tells us little, on its own, about which of its mechanisms is responsible.

---

## 4\. What did the prover do that our swarm does not?

The prover is the programme's demonstration system. Explorers work independently, proposing approaches to a research-level mathematics problem and recording them as nodes in a tree of attempts. A promising node is handed to a proving team of four agents, which share a message board and a working folder and develop the proof together. A separate judge checks the result. The teams' findings return to the explorers, but their internal messages do not, and the explorers can see the teams' workspaces without inheriting their conversations. When a proof fails, exploration can resume from another node rather than continuing down the failed path.

Independent exploration, intensive teams, and a boundary between them

Left: a schematic of the published design, not a complete execution graph. Right: reported results on 23 problems from two monthly sets of recent mathematics papers, with median cost per problem in each month.

The publication reports that a lone agent solved 35% of 23 problems, one proving team 57% and the full system 78%. The repository qualifies all three figures. The lone-agent figure counts a problem as solved if any of up to eight runs in September, or four in October, solved it; a single run solved 4 of the 23. The nine September problems were the development set on which the prompts and stopping rule were built, and the October set was largely the problems a single lone run had failed, a selection that favours the other arrangements in the comparison. The median cost per problem was around $12 and $27 for the full system, against well under a dollar per lone run. And a proof counted as accepted when the judge, the same model as the solvers run at higher effort, accepted it and its answer matched the paper's. As the repository says, "No person has checked these proofs."

So the prover does not show that collaboration beats independence at equal cost. It shows something more specific and, for us, more interesting: a working arrangement in which intensive local collaboration and wider independence coexist, separated by a boundary that lets findings through and keeps conversations out. Their teams think together on one page. Their explorers stay diverse because they read the teams' results, not the teams' discussions. I will call this *selective permeability*.

Our swarm has the second half of that arrangement and not the first. Each participant works in its own context window and on its own branch of the repository. Participants meet one another's work all the time, but only once it is finished and written down. While watching swarms run, I have seen participants converge on similar lines of work independently. I have not seen one reach into another's investigation while it was under way. That was partly intended: we did not want participants to merge into a single shared context, which would make the whole swarm one collective clone. But it leaves a form of collaboration unexplored.

Three ways two participants can affect each other's work

Conceptual. Only the first is something the swarm does today; the other two describe possibilities, not observed behaviour.

The figure separates three forms. In *successive participation*, one participant meets another's finished product; this is what the repository already provides. In *emergent sequential collaboration*, two participants working on related items take turns along a chain of steps that neither could finish alone, without returning the work to the shared pool of open questions at each step. That would save the delay and loss of repeated handoffs. The risk is that a temporary relation hardens into the fixed task pipeline we deliberately took apart. In *intensive collaboration*, two investigations still in progress affect each other directly.

When I introduced regulating pressures in [The stigmergic turn](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-01-letting-go-4-the-stigmergic-turn/index.md>), I took my image from René Thom's swarm of mosquitoes, in which each insect moves at random until it finds the rest of the swarm on one side of it, and then hurries back into the group. Deleuze and Guattari use the same swarm in a different way.

> "Thus stability is assured in catastrophe by a barrier."

Deleuze and Guattari, *A Thousand Plateaus*, plateau 10, "1730: Becoming-Intense, Becoming-Animal, Becoming-Imperceptible…", [p. 245](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>), quoting Thom on the borderline of a swarm.

For them the mosquito at the edge is the *anomalous*: the member at the shifting boundary of a multiplicity, where it can change its nature rather than only hold its shape. Read that way, the same image extends the earlier design.

| What sensing did in the stigmergic turn | What it could also do |
| --- | --- |
| Maintain the collective's form | Reveal opportunities for new connections |
| Pull participants back when cadence is lost | Draw investigations into temporary collaboration |
| Prevent the swarm from dissolving | Let encounters change what the swarm is made of |

The mechanism I have in mind is an invitation, not a directive. Suppose a participant finds an exact mathematical identity whose consequences reach beyond its own investigation. It could leave the identity in the repository together with the open question it raises, marked as an invitation. Another active participant whose work it bears on could take it up and open a local exchange. Neither would need to read the other's whole history, and neither would give up its own investigation. The invitation could go unanswered. It should not become a score, a quota or an obligation to collaborate. The repository is already full of communication; what it lacks is occasions for collaboration.

Why expect such an exchange to produce anything that two finished records would not? Heinrich von Kleist's essay [*On the gradual construction of thoughts during speech*](<https://de.wikisource.org/wiki/Ueber_die_allmähliche_Verfertigung_der_Gedanken_beim_Reden>) gives an answer that is familiar to programmers as rubber-duck debugging. Stuck on an algebra problem, Kleist would start explaining it to his sister, who had never studied mathematics, and find the formulation as he spoke. He adapts a French saying to put it: "l'idée vient en parlant", the idea comes in speaking. Nothing helped him more, he writes, than a sudden movement from his sister as if she were about to interrupt. She supplied no knowledge; her presence changed how hard he thought.

> "operating by relays instead of forming an image"

Deleuze and Guattari, *A Thousand Plateaus*, plateau 12, "1227: Treatise on Nomadology: The War Machine", [p. 378](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>), on Kleist.

Deleuze and Guattari read Kleist's exchange as thought "grappling with exterior forces instead of being gathered up in an interior form". This is the precise claim behind this post's conclusion: an interaction can produce knowledge that neither participant had before entering it. For agents it is a hypothesis, not a demonstrated result, but it does not depend on whether machine reasoning resembles human thought: it concerns the conditions under which reasoning develops, not the reasoner. And the character of the encounter matters. I find it most in conversation with my barber, whom I have known for years. Familiarity makes it cheap to be understood. His different knowledge changes how I must put things. The conversation comes round at intervals rather than on demand, and neither of us is obliged to have it. Each of those qualities has an analogue between agents, and none of them is maximal sharing of context. Some difference between participants may be exactly what makes the exchange productive.

---

## 5\. Where this leaves the swarm

Each stage of the swarm's design removed a relay that thought had to pass through. We began with a person in conversation with a single agent. We spread that across many agents with a coordinator relaying between them, then removed the coordinator so that the repository itself became the medium, through claims and records on the one hand and the changing code on the other. We then stopped requiring participants to take predefined tasks, so that they could [form their own questions](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-02-from-choosing-tasks-to-inventing-research-problems/index.md>), and began to treat fragments of an investigation as able to [outlive the session that produced them](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-12-01-letting-go-5-the-splendour-of-the-short-term-idea/index.md>). But in freeing each participant from a command structure, we did not free it to take part in another's thinking. Its investigation could stay sealed even in a richly connected environment.

The stages the swarm's thinking has passed through

Conceptual. The first five stages are in place in the swarm's design; the sixth is the question this post raises.

The next possibility is neither a return to orchestration nor a merging of contexts, but temporary relations through which thinking can develop: at a boundary that lets findings through, among participants that stay independent, with several such couplings forming in different parts of the work at once. The encounter need not be simultaneous, the participants need not share an objective, and the idea need not survive in its first form.

There is already a hint of what this looks like when it works, across rather than within an organisation. A recent [paper from Anthropic](<https://github.com/anthropics/formal-math/blob/main/isp-hilbert-spaces/paper.tex>), credited to one of its research models, claims a counterexample to the invariant subspace problem on Hilbert space, formalised in the Lean proof assistant. Its related-work section records that on 5 November, while working on the proof, the model read a summary of a construction from an OpenAI result on hyperinvariant subspaces and took inspiration from it. Both build an operator from shift-like blocks. Where the earlier construction separated the blocks with projections that commute with the operator, the new one couples copies of a block by small perturbations. Whatever mathematicians conclude about the result, the documented route is the point here. A construction passed between AI research efforts at two organisations that never shared a context, and it changed on the way. That is reuse at a distance, and not yet two live investigations thinking together. It is a hint of the relay we have not yet built inside the swarm.

Making agents work together beyond what independent agents achieve has long been a goal of the field. A matched-budget study by the research group Paradigm 3, which [we discussed when dropping the coordinator](<https://lmmx.github.io/mibz2/pr-preview/pr-2592/blog/2026-11-26-dropping-the-coordinator/index.md>), found that self-organised teams did not yet beat a single agent restarted with fresh contexts. Agent Management Science does not settle the question, but its prover shows an arrangement that does more than add agents.

**Where things stand.** Nothing described in [section 4](<#4-what-did-the-prover-do-that-our-swarm-does-not>) exists in the swarm today. Its standing instructions permit participants to converge on a line of work, but provide no invitation that one participant can extend to another, and I have not observed intensive or sequential collaboration between live participants. Section 3 applies before anything is built: an invitation mechanism, if tried, should be judged as a framework change, against a stated expectation and over comparable runs, not by the impression of the next swarm. The groupthink transcripts deserve reanalysis before any rule about exposure is written, and Shepherd-style replay is worth a bounded trial as a way to test framework changes counterfactually.

The swarm may become more capable not by adding thinkers, but by adding the relations through which thinking becomes possible. That is a research question, and Agent Management Science has given us better tools to ask it.

---

**Sources:**

- Barrett Lattimer, Derek Chong, Ananjan Nandi et al., [Agent Management Science](<https://agent-sciences.org/blog/ams/>), Agent Sciences Research Initiative, 1 December 2026.
- [Agent Management Science experimental results](<https://github.com/agent-sciences/agent-management-science-results>): the [groupthink](<https://github.com/agent-sciences/agent-management-science-results/tree/main/groupthink>), [contingency](<https://github.com/agent-sciences/agent-management-science-results/tree/main/contingency-theory>), [superstitious learning](<https://github.com/agent-sciences/agent-management-science-results/tree/main/superstitious-learning>) and [prover](<https://github.com/agent-sciences/agent-management-science-results/tree/main/prover>) folders, read on 4 December 2026.
- Simon Yu, Derek Chong, Ananjan Nandi et al., [Shepherd: Enabling Programmable Meta-Agents via Reversible Agentic Execution Traces](<https://arxiv.org/abs/2605.10913>), arXiv:2605.10913, version 3.
- Claude and Anthropic, [A counterexample to the invariant subspace problem on ℓ²](<https://github.com/anthropics/formal-math/blob/main/isp-hilbert-spaces/paper.tex>), related work and AI usage statement.
- Heinrich von Kleist, [*Über die allmähliche Verfertigung der Gedanken beim Reden*](<https://de.wikisource.org/wiki/Ueber_die_allmähliche_Verfertigung_der_Gedanken_beim_Reden>); English translation by Michael Hamburger (1951), pp. 42–43.
- Gilles Deleuze and Félix Guattari, *A Thousand Plateaus*, trans. Brian Massumi (University of Minnesota Press, 1987), pp. 17, 33, 241, 245 and 378; our [working account of the plateaus](<https://github.com/lmmx/mibz2/blob/c2e5a324407f83f4f0d4bf857b41ec6917003723/docs/journal/2026-11-26-rhizome/deleuze-guattari-account.md>).
- Pierre Rosenstiehl and Jean Petitot, [*Automate asocial et systèmes acentrés*](<https://github.com/qu-reeds/asoc-autom/blob/master/texts/automate-asocial/translation.md>) (1974), English translation.
- The [Agent Management Science journal](<https://github.com/lmmx/mibz2/tree/ee6831ba1ef9f00985d172127456bb6e6536efea/docs/journal/2026-12-03-agent-management-science>): the first reading, its critiques and the redrafting conversation from which this post's argument was developed.
