# 01 — From decentralised agency to calibrated physical experimentation

3 December 2026. Owner's spoken discussion, first section. Lightly edited transcription: removes recording interruptions and repeated recap, retains the argument and its order. Not a finished blog post. The owner paused at the ten-minute transcription limit.

## The earlier move to acentered systems

Previously I've written a blog post about how I made the decision to drop the coordinator agent. This was quite intuitive to me. When I looked at how the approach of message boards, message passing and all this was becoming very language-heavy, there was a domination of the process by bureaucracy. You move from a situation where, ideally, things would just happen in the right order to one in which the majority of the speech that happens is only there to keep everything in check.

Imagine human programmers: instead of doing the actual work they were there to do, writing code, they get stuck in meetings, constantly talking about what they would do. Everything is hypothetical. It isn't productive discussion. It's simply who's going to do what, where are we going to sit, where are we going to write our ideas, which particular files are we going to read to understand how to do what? That is what I would call process theatre, or perhaps process administration, rather than the actual work itself.

I've already written a blog series about how we moved from teams of autonomous agents in which one was a coordinator, dropped the coordinator, and instead had acentered systems — without a centre. We moved away from pre-established roles and inboxes for those roles, which meant we could be much more flexible and scale more like serverless setups, from lots of workers down to nil. I won't belabour that again, because this time I want to talk about a different topic: physical experimentation. In some regards it's specific to my setup, but in others I think it's useful to consider generally.

## Miscalibration between the experimental and target machines

One issue I found when trying to iterate was that you cannot use cloud agent virtual machines to do accurate performance testing for my target without qualification, because they differ in some ways from the machines the software is going to run on. You might think this is potentially good because the difference I'm talking about isn't that they're small and constrained: it's the opposite. They have a very large L3 cache. You might think that's great, that you've got a powerful system and can run experiments faster or showcase the full power. I don't think that's what it shows.

What has repeatedly happened is that I've encountered miscalibration between the machine an idea was developed on and the machine it was validated on. I'm using these cloud agent VMs in a swarm setup, but even before I shifted to a swarm rather than a team, I was probably encountering the same failure mode without realising it. Performance of my software is very much limited by the role of the cache.

I'd made the wrong assumption that, if anything, my local machine would have more resources than the cloud one. In fact the L3 cache of the cloud agent VM I'd been using is ten times bigger than mine. I looked it up and this isn't something wrong with my machine; some servers have very big caches. Any performance I measure may well be poorly calibrated.

In every development exercise you have to come up with a gold standard. My local machine is the one I want to develop for, not the cloud agent VM. I think my machine represents a more representative machine for most users. Making use of the much larger L3 cache can produce gains that don't carry over to the machine that's more realistic. Ultimately I want to benchmark the performance on my own machine. I don't want to go into that too much; it's a decision. You have to make these decisions.

Another decision is to use Wikidata as the most important dataset out of those I use. Text is my secondary one, and Pattern and Random are relatively deprioritised. That isn't to say I've made them perform worse. Wikidata is a reasonable expectation of how the data should look, and it's also the dataset that got me interested in this problem of how fast I can decompress bzip2 data.

## Shift left

So far I've introduced the problem. I want to develop a narrative rather than just say to a blog-writing agent, go and write the blog. Often they write an underwhelming piece because they don't know how to structure it or what to draw on. In my head it can be a particular way.

The first thing is miscalibration and the fact that I needed to solve it. When I thought about it, it occurred to me that I wanted to do something like shift left. In cybersecurity or information security, you use the phrase shift left to mean that a consideration should be performed earlier in the process. Security isn't just an annual penetration-testing audit; it should be something everyone in a company thinks about, often the developers, not as an afterthought but as a core primary activity. The more systemic the problem, the more you have to think this way.

The miscalibration I was encountering seems like a systemic issue.

## Rhizomatic research and the ideal-parts matrix

I've previously blogged about how I've started to consider this agent swarm as rhizomatic: an acentered system rather than a tree-shaped, arborescent or filiative structure in which a single idea begets one or more implementations which beget variants. That's a very tree-shaped approach to development, research and prototyping.

I've moved away from that towards an approach informed by the writing about swarms, acentered systems and rhizomes in *A Thousand Plateaus* by Deleuze and Guattari. I found it very informative, mainly in the first chapter. In regards to how research and development should proceed, they discuss encounters and offshoots. I did a close reading of this in relation to my development system.

One of their slogans, as I recall it, is to make offshoots rather than sowing seeds. You encounter a similar idea elsewhere, for example in economic theory or politics, in the phrase about picking winners. I think sowing seeds and picking winners can be understood together, versus making offshoots and having a network of encounters, almost like Brownian motion, but obviously not random and thoughtless.

In my mind you've got a bunch of things you're working towards, rather than dictating at a high level how that should proceed. I've got algorithms and I'm trying to improve them. I shouldn't just take a high-level look and say, let's try and shrink the size of the representation of the permutation we decode to decompress the file. That's a surface-level approach.

A decompression program is in one sense a linear thing: you start with compressed data and end with decompressed data. The typical mode of development is just to iterate on that. My different approach has been to break it down into parts and model the performance of each part in what I called an ideal-parts matrix, something I got out of performance analysis of algorithms course material, textbooks and slides.

If you swap out a part of the algorithm with a precomputed value that you would otherwise spend time making, how much does that speed it up? That gives you a sense of the relative optimal performance or lack thereof of a particular part. If you do that to multiple parts of the system at the same time, you get the interaction between them, which can sometimes show an outsized gain from speeding up some parts together. This isn't something I expected, but it came out of the research. I think that gives this biological, rhizomatic, cross-pollinating idea or analogy.

Having broken down the linear decompression system into component parts, you want to innovate, invent and come up with new ideas. There are lots of ways you can do that. I was repeatedly hitting the problem I've now diagnosed as miscalibration: I was using VMs not representative of my machine in one particularly important capacity, cache size.

I'd spent a lot of time thinking about and trying to innovate on performance in relation to cache retention, meaning how much of the data relevant to decompression you can keep in the machine's short-term memory. If you're not able to get a valid readout of that, you're not going to get a valid design. That's then going to fail validation, which is repeatedly what I saw. I tried to come at it from lots of angles. But if you have a bad map, you can't get to the destination. I was being sent off with a dodgy compass that was pointing in the wrong direction sometimes. This often led me astray. I think this is one of the systemic biases I'll be able to fix.

## Release preflight and the timing of validation

I'm going to try to use my local machine earlier in the development process. Having explained all that, let's talk about how.

What happened today was I went to cut a new release — or rather, I've decentralised this so that it proceeds autonomously, so the agent swarm went to cut a new release. It does many things in preparation for that, including a release preflight. One of the preparatory checks is performance and whether we get any speedup.

There are lots of ways you can measure your system and some are misleading. The north star should be wall time: how long it takes to run. Other measures, including CPU time, can be misleading when you've got a system as optimised across multiple threads as mine, running parallel computations. The preflight checks how long it's going to take, for Wikidata in particular but also the other corpora, and whether it's better or worse than the last release. The details of why CPU time can mislead might be useful in the blog, but I don't want to get sidetracked here.

I'd previously got away with not having regressions, or rather there was a regression: this was a known process failure but I think I overlooked it as relatively minor, or didn't stop to think closely about it. I experienced a few percent regression. I think I'd previously been testing performance after release, which obviously is silly. I'd moved it to preflight, so now it checked before release. That's the point at which it said there was a regression in performance.

CI would be another approach, but I'd looked into that when I started and decided I didn't want to use CI as the gold standard for performance because its runner had different properties. I wanted my local machine. In some ways that makes it awkward, but in other ways it's helpful to think about a system with that constraint: you have one system you want to use and you want agents to operate on it.

## Cooperative interleaving as a process intervention

The way I came up with was to have a workstation queue. Release preflight takes about an hour, I think, but sometimes a job takes five minutes.

The meat of the idea is that instead of having really big jobs, you probably can cut them up into smaller ones and potentially interleave them. Whether this has performance implications I've not really looked into yet. But it will have process implications, and potentially that's the important part, because it will allow me to do the shift left I've been talking about. Instead of validation naturally coming at the end of the process, we can have it earlier.

## Eliciting control rather than maintaining it

Another aspect is that I've increasingly moved away from maintaining control and instead have tried to elicit control in the system by designing the system in a particular way. That's part of the story here as well.

When it started out, I was keeping a short leash on the agents developing the system. I was literally saying, now do this, now do that. I was using chatbots to send messages to agents via an inbox that was a pull request comment thread on the repo. Now I've completely moved away from that and don't send messages to order them what to do at all.

First I moved to having tasks in the repo, claims associated with pull requests, which they just picked up as work tasks. They were also in the repo in various places, one of which was a Python script that produced a brief an agent could read as Markdown output.

Secondly, I moved away from tasks as well, because again it felt too linear, too prescriptive: there is this task and that task and the other task. In my head this wasn't really the proper sense of freely associative offshoot creativity that Deleuze and Guattari had advocated for establishing in acentered systems.

Instead, there should be a capability, something more like a research programme. This is a lot like how science works. We have fields like structural biology, and within that subfields like protein folding, and then individual labs organised around principal investigators or PIs. Obviously it's coordinated by funding bodies and research institutions, but it's also decentralised. Control isn't held centrally. They don't say there will be one research lab here and it will study one thing; instead they are given autonomy over their research direction…

*Paused at the ChatGPT ten-minute transcription limit.*

## Editorial notes for later development

- The owner's machine and dataset preferences are explicit research choices, not claims that every user's machine or workload has those properties.
- The tenfold L3 difference and release chronology are the owner's recollection; check the pinned machine facts and release records before publication. Distinguish cache capacity reported by a VM from the cache actually available to a workload.
- The philosophical references and slogan are recollections, not verified verbatim quotations. Check the relevant edition and the earlier blog before quoting or linking.
- The transcription's repeated recording recap and verbal corrections were consolidated, not treated as a separate argument. The final unfinished thought remains open.
