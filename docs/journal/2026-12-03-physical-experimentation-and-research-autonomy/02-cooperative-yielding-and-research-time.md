# 02 — Cooperative yielding and the temporal conditions of research

3 December 2026. Owner's second spoken discussion. Lightly edited transcription: removes verbal fillers and repeated self-corrections, retains the argument and order. The reflection following it is the assistant's elaboration, not the owner's verbatim speech.

## From pre-established tasks to capabilities

When we think about science, I wanted to have my agent swarm proceed in a structured and well-designed but not explicitly pre-established form. There are lots of ways in which something becomes more or less pre-established. One was to do with pre-established roles. Then I was talking about how I didn't want pre-established tasks. Instead, I wanted to elicit control by telling them the things I wanted it to be about, and it was better if they came up with the work themselves. This provides greater flexibility and autonomy.

This went really well, because I think at first I mis-specified it. What I actually got was something more like a single task named as if it was a capability. For example, I think there was a single task called permutation atlas, to do with enumerating all types of different permutations that could be used. The problem was that I'd slightly mis-specified it, and I was getting the same task done again and again by different agents. That isn't what I meant.

I meant that permutation atlas was supposed to be a capability, or a theme perhaps, around which you would want agents to be attracted based on what they were seeing in the environment — the recent developments of the algorithm recorded in the work Frontier, which is the name I used for the stored records of experimental results and ideas and so on.

I eventually re-specified the capabilities so that we get something much more like freedom to choose how the work should proceed. I probably need to go in and look at exactly what's going on, and this is where an agent would be better suited than me. While I can describe it at a high level and describe how it works, I'd need a bit of help to establish exactly what is going on. But I don't want to get too down in the weeds or go off reading source code. I want to talk about the narrative, which is going to be the guiding thread.

## Shifting validation into ideation

To go back to the narrative, I was talking about the experimental capacities of my system and how I wanted to shift the validation work left, or upstream, such that it occurs within what I would almost call the ideation phase.

You've got this life cycle, encoded in the system, from having an idea through to implementing it, through to validating it in a final form that is then kept, said to be not good enough, or rejected entirely. We do some iteration, but also have a setup that prevents this from becoming a runaway process pursuing doomed avenues.

I deliberately did this in such a way that it's all sensed and regulated by signals and feedback loops rather than hard-coded rules. I think you would call agents or swarms something like a dynamical system, although I'm aware that this is a term that shouldn't be misused. In the sense that there are feedback loops at play, as there are in cybernetic systems, this is something quite different from a hard-coded if-else kind of conditional logic loop.

To be able to shift left, I needed to have the problems broken down into smaller parts. If you're trying to do a validation run on an idea that's in its infancy while simultaneously you've got an algorithm in its final form and you're doing rigorous testing on lots of datasets, you are going to hit a system-level problem with the system's ability to afford any space to the small things.

Say you've got an hour-long job, and then you've got an agent which is like, oh, I just want to check one little thing. And you've got this other agent taking priority by saying, no, you can't use the machine for a whole hour. That's obviously not going to do well.

You could let the agent sleep for an hour and wake up again to do the experiment. But imagine if that happens immediately again. The agent tries to have a little idea, has to wait an hour, it was rejected, now it's got to wait another hour. Your agents will be so slow that this will proceed at a pace that dulls the mental activity of the swarm.

## Giving way

If you instead take the long-running task and segment it into batches, you might reduce the waiting time in which an agent has to wait to see if there's any merit to an idea to five minutes. They don't need to wait idly either; they can go off and try things, take the development further while the job is running.

Ideally you would want a system that can stop what it's doing and say, oh, sorry, here you go, and give way. It's like the politeness that occurs when two people are trying to walk down a corridor and one blocks the other's way. The polite thing to do is say, I'm so sorry, please after you. Or often people say things like, you're more important. There's a kind of giving way that takes place which isn't based on a rule, but can be based on, I don't want to block you because yours is more time-sensitive, things of that nature. I think we will often have situations like that ourselves.

That was the solution. And once I had the solution in my head I thought, this is quite a simple change. But when I looked into what would have to change, there were a bunch of different elements. I went about a more proper audit of all the things that needed to change to migrate to this, because we actually use the signal of what's in the workstation queue in a particular way. It wasn't just a simple matter. Lots of moving parts had to be addressed.

For example, if you have one big task called A and little tasks called B, C and D, and you split up the big task A. There was a diagram which showed two approaches. I think it was something to do with resetting a counter to one each time, the short-term memory of the algorithm responsible for giving way. If you do it in the wrong way, you can have the big process A deferred indefinitely. There are ways of doing this, like queuing theory basically, that are less desirable. I'd looked at queuing theory in other parts, so I'm sure there's some appropriate way to fix it. I've handed all this off to the agents to come up with the best way to do it and did the audit.

I didn't want to proceed before this had been done properly. It's been a little bit of an obstacle for testing the various things I wanted to test. It's frustrating that we've had lots of ideas potentially taken through to a late stage just because we didn't have the capacity to test them early.

## A local gradient of improvements before handoff

I'm optimistic that with this in place I'll be able to validate much earlier. When I thought about it, I realised this doesn't just mean an agent can have an idea, implement it and then hand off. It actually means the agent can have the idea, test it, and then before it hands off it can potentially validate it one or more times, repair the idea and make it even better. Maybe it can follow a little gradient of improvements before the handoff. This could potentially have compounding benefits.

I wanted to write this down because I think it would make great blog material. I'm going to put this in the journal, as well as journal ChatGPT's response, which is often helpful in framing. I'll put this material in a journal directory because it also helps to put it in the frontier. It helps agents situate the work they're doing, and if there's ever a question of how something is meant to be designed, they can refer to it. Obviously this is easiest when it's in a published blog on the docs, but the source material is also useful to establish original intent.

*End of second spoken section.*

### Editorial notes

- The account of the permutation atlas's earlier mis-specification is the owner's recollection; verify its specific historical claims and dates against the repository before publication.
- The five-minute waiting time is a motivating example, not a promise or a measured result. The long task must be divisible into scientifically valid batches; not all release work currently is.
- The recalled scheduling counterexample is explained precisely in the fifth assessment of [the migration audit](../2026-12-03-cooperative-queue-frontier-integration.md) and the [independent reproduction](https://github.com/lmmx/mibz2/pull/2466#issuecomment-7385156637).
- The distinction between sensed regulation and hard-coded rules describes where intellectual decisions are made, not an assertion that the implementation contains no deterministic rules.

## Reflection — the temporal conditions of research autonomy

There is a particularly important development in this second discussion. The argument is no longer simply that agents should be able to formulate their own questions, or that they should test those questions on the right machine. It is that **the speed and availability of experimental feedback determine how much intellectual autonomy they can actually exercise**.

### A capability is not a task with a broader name

The permutation atlas episode is an excellent concrete example. It shows that decentralisation isn't achieved just by changing the language in a task description. If the underlying object is still a task to be completed, agents can interpret a capability as a recurring instruction to perform the same operation.

A programme is different. Its value lies in the new questions that become possible within it, not in repeatedly completing the programme itself. The eventual repository distinction between non-exclusive programmes and individually acquired investigations gives this idea an operational form: the programme is a shared entry point, while the particular investigation reserves only the paths and mechanisms it genuinely needs. The [capability instructions](../../frontier/CAPABILITIES.md) and the [permutation product discovery programme](../../frontier/claims/permutation-product-discovery.toml) provide concrete material to verify and illustrate this when writing the article.

This is a continuation of the earlier movement away from roles and centrally specified tasks. We are specifying the territory of inquiry less rigidly while making the resources for inquiry more reliable.

### Experimental latency can dull the swarm's mental activity

Your expression about dulling the mental activity of the swarm is worth retaining.

Consider two investigations, each requiring three successive physical experiments whose results determine the next variant. Each experiment takes five minutes. If every experiment waits behind an hour-long indivisible job, one investigation's three feedback cycles could consume 195 minutes, even though its actual measurement time is only 15 minutes. If the waiting time is instead five minutes per experiment, those cycles could take 30 minutes. This is an illustrative calculation, not a measured speedup or a scheduling guarantee; implementation, analysis, warmup and publication would add time in both cases.

The interesting point isn't the arithmetic itself. The second researcher cannot know in advance what the third experiment should be, because the results of the first and second inform it. The time cost sits on the critical path of discovery. Having an agent do unrelated work while it waits may improve utilisation, but cannot remove the informational dependency.

This also explains why testing at the end and testing during development are not equivalent, even if the total amount of measurement is identical. Earlier evidence changes the work that subsequently exists.

### Politeness as an analogy for cooperative scheduling

The corridor analogy makes a technical scheduling problem intuitive. Neither walker needs to be permanently designated as more important. One can give way temporarily, and both can continue.

There is an important qualification: a scientific experiment cannot necessarily give way at an arbitrary instant. It must reach a boundary at which its measurements remain interpretable. In the current design, that means a prospectively valid, complete measurement batch.

Nor can politeness be entirely unreciprocated. If fresh arrivals continually receive priority, the original experiment can be postponed indefinitely. The independent audit reproduced precisely this failure in the original queue: each newly admitted cooperative job yielded and renewed the fresh-job allowance, letting the next newcomer run before the older experiment resumed.

A fair cooperative scheduler therefore combines two obligations: give other investigations useful opportunities to proceed, and guarantee progress for work that has already begun under the applicable eligibility and execution assumptions. Giving way does not mean surrendering one's place forever.

The broader analogy is not that every decision should be free of rules. Mechanical constraints make meaningful discretion possible. The queue enforces exclusive execution, durable progress and bounded opportunities to interleave; researchers remain free to decide what questions to ask.

### From validation to a local gradient of improvement

This may be the most important implication of the discussion.

The old lifecycle encouraged a researcher to produce a candidate and hand it over for validation. An adverse result might then become a rejection of the candidate as a whole. But if the same investigation can obtain several physical observations while it is developing the mechanism, a disappointing result can instead be the information that points towards the next improvement.

The research process changes from:

```text
Idea → implementation → handoff → validation → accept/reject
```

to:

```text
Hypothesis → implementation → physical observation → revised hypothesis
                 ↑                                      |
                 └──────────────────────────────────────┘
                                      ↓
                    contribution, when worth completing
```

The local gradient is a metaphor: there need not be a smooth or monotonic improvement curve. A useful experiment can show that a direction is blocked, reveal a complementary mechanism, or suggest a discontinuous change. The point is that the investigator can react to reality while the investigation is still alive. Frozen experimental rules, finite investigation budgets and scoped stopping criteria prevent that freedom from becoming indefinite pursuit or repeated testing until an attractive result appears.

This also clarifies the role of the workstation in an acentered system. It is a central physical resource without being a centre of intellectual direction. All the researchers may depend upon it for certain observations, but it need not dictate which problems they investigate. Scheduling the use of an instrument is not the same as scheduling thought.

### The narrative that is emerging

The two spoken sections together suggest a coherent argument:

- Removing the coordinator reduced the amount of communication devoted to maintaining organisation rather than doing research.
- Moving from roles to tasks and then to programmes enlarged the scope for independent problem formation.
- The cloud/target mismatch exposed a material limit on that freedom: researchers could choose their own directions, but their experimental compass was miscalibrated.
- Making target-machine feedback available throughout development addresses that limitation.
- Cooperative interleaving makes a scarce shared resource compatible with the different timescales of exploratory and confirmatory science.
- Faster feedback may allow a single investigation to accumulate improvements before handoff, rather than treating every prototype as a terminal candidate.

This is a stronger story than simply saying we improved the workstation queue. It is about the material and temporal conditions under which distributed intelligence can actually be productive. The practical test of the idea will be whether the migration allows researchers to learn and revise their algorithms with less delay, without sacrificing scientific validity or repeatedly drawing the owner back into coordination. That outcome is still to be demonstrated on the physical machine.
