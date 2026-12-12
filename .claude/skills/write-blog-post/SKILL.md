---
name: write-blog-post
description: Use when writing or revising a post for the mibz2 research blog (docs/site/blog/), before publish-page. It covers the writing itself: the claim, the argument, the opening, the reader's questions, measurements and the house style.
---

# Writing a blog post

`publish-page` checks how a post renders. This skill is about the text: what the post claims,
the order it argues in, where a reader would get lost, and how it reports measurements.

The rules come from three sources, cited by tag:

- **[X]**: the simulated-reader protocol of
  [exegenius](https://github.com/lmmx/exegenius): its README, `calibration/PROTOCOL.md`,
  `calibration/fidelity/README.md`, and the journal entries `2026-10-10-reader-model`,
  `2026-10-11-reduction`, `2026-10-11-argument-plan`, `2026-10-11-aha-moments`,
  `2026-10-11-goal-kinds` and `2026-10-11-fragmentation-and-collapse`.
- **[E]**: the maintainer's own edits to posts. These are 119 atomic commits: the blog
  PRs' own commits (#96, #119, #121, #123–#127, #135, #136, #138–#144, #152, #163,
  #165–#167, #191, read through `gh api repos/lmmx/mibz2/pulls/N/commits`) and the direct
  master commits `git log -- docs/site/blog` lists. The commit SHAs are listed under
  "The evidence".
- **[P]**: the conventions the published posts share (`docs/site/blog/*.md`).

## First: is it a post at all?

**Start from what actually shipped, not from narratives.** Before pitching a software advance, run
`python3 frontier/tools/frontier.py news` (read-only) to list `default` and `experimental` rows in
`frontier/ledger.tsv` merged since the newest published post and not yet named by any card.
An `advance` card past `idea` must list `changes = [<PR numbers>]` (verified by `frontier.py check`
against `frontier/ledger.tsv` and `origin/master`); a `discovery` card must list existing paths in
`evidence = [...]`. A `methodology` card must list existing `evidence` and `use` paths.

**The blog is for something worth telling the world** (Louis, 27 November 2026: "process
narration is extremely uninteresting, theoretical discovery and advancement of the software
itself is interesting, and positive findings far outweigh negative results"). Before writing,
state the post's news in one plain sentence that a researcher outside the project would care
about. That sentence is the blog card's `news`, and its kind is `discovery`, `advance` or `methodology`.
- **Not a post:** an account of how the work was organised, reviewed, queued or merged; a digest
  of recent PRs or deltas; a negative result on its own (a candidate the hardware rejected, a
  design that missed its gate). These go in the lab notebook, `docs/notebook/`.
- **A negative result** reaches the blog only inside a positive finding it explains or a material
  methodological refinement it evidences.
- **Methodological development (owner direction, 1 December 2026):** a materially new research
  approach actually in use is news even before its intended outcome is established. Explain the
  previous approach, the new intellectual framing or search strategy, concrete use and remaining
  uncertainties. An explicitly owner-committed redefinition grounded in actual changes may be
  explained now, clearly distinguishing the commitment from implementation and observed effects. Do not confuse this with a speculative plan, routine work organisation or an
  experiment diary. Check coverage and update the original introduction when new evidence
  materially changes its conceptual account. The introduction is also durable shared context
  for later research participants, but must still be written for an outside reader.
- **One finding or methodological development per post,** named in the title. A title that lists three events is a digest.

**No internal shorthand, anywhere in the body** (Louis, 27 November 2026: "the use of shorthand
is particularly egregious"). The swarm's own notes are written for agents who know the project,
so draft from the evidence, never by condensing deltas or notebook entries. Say what each thing
does instead of naming it by its id:
- **No claim ids or code identifiers as names:** not `scanner-seam-window` or `READY_BYTES`, but
  "a change that let the scanner keep a sliding window of input" or "the cap on bytes waiting for
  the reader".
- **No PR or issue numbers, commit hashes or verdict labels in the prose.** Put the references in
  the closing Sources list.
- **Numbers are prose, not code:** "1.9% faster", never `1.89%`.
- **Code formatting is for code** that the reader is shown, and rarely needed in a post.

CI's reader gate (`check_prose.py`) fails a new or changed post that exceeds the shorthand limits.
Passing the gate is the floor, not the standard: a post must read as an essay to a stranger.

## The workflow

**Iterate, ship, re-ship** (Louis, 22 November 2026, after four posts went out big bang and each
took three full rewrites before anything was live). A post is live first and right second:
- **Version 1 within minutes.** Read the sources, write the result, the key numbers and one
  figure, run the strict build and `check_render.py`, open the PR, and merge it yourself once
  the applicable mechanical checks pass. Standing authority (Louis, 26 November): no human
  approval, independent editorial sign-off, screenshot loop, prose-share trimming, preview
  or deployment wait before publication. This applies to subsequent blog-only PRs too.
- **Then re-ship in small PRs,** each merged as soon as it builds: the framing, further
  figures, fact-check corrections, prose trims, the reader's corrections. Each PR is one
  change, and each one goes out.
- **Never hold a draft to perfect it.** A correction from Louis or the Coordinator lands on a
  live post as the next small PR, not as another unpublished rewrite.
- **Live means deployed.** Check the page at https://lmmx.github.io/mibz2/ after merging and
  report it live only once it serves the new version. Deployment is an observation, never a
  gate or a reason to hold a blog claim or wait for the maintainer.

The steps below are what each version improves toward, not gates before the first one.

1. **Plan** (steps 1–4 of the protocol below). Write down the target claim, the reader,
   the argument path and the goal questions. Do this before drafting, in a scratch file
   that isn't committed. When the post relays or responds to material (a thread, a review,
   a set of relayed messages), read **all** of it first, then decide what to drop (step 1a).
   Sampling "the most relevant" parts before reading the rest is how the centre gets missed.
2. **Draft** to the plan, following the house rules.
3. **Simulated-reader pass.** Give a fresh reader the draft and the reader profile, and
   nothing else: a subagent where one is available, or failing that, a separate pass in
   which you read only the rendered text. Have it answer the goal questions and record
   where it got stuck (step 5). Then check every fact against its source (step 6).
4. **Revise** for what the pass found. Restructure; don't append. Then run the pass again
   on the revision, with the held-out goals as well. A converging revision has fewer stuck
   points, and few new ones.
5. **Publish** with `publish-page`: version 1 needs only the strict build and
   `check_render.py`. Screenshots, `look_pages.py` and prose trims come in the follow-ups.

## The protocol: from claim to transfer

### 1. The target claim, up front

Write one sentence saying what the post establishes. A config's `target` and the root of
an argument plan state the result the whole wiki serves [X: README, argument-plan]. That
sentence becomes the dek and the description, and the opening states it in full.

- The dek and the description say **what the post finds**, not what kind of post it is
  [E: d6facc2a, e98f35dd, 6a9608e5, 1d2f8cff].
- The conclusion comes **straight after the question it answers**, not in the last
  paragraph [E: e98f35dd: "The post's conclusion arrived only in its last paragraph. It now
  comes straight after the question it answers"].

### 1a. Relayed material: its centre, and our part in it

The #689 post on the Riemann proof failed here, and #690 rewrote it (Louis and an
independent review, 21 November 2026). These rules come from that pair.

- **State the material's central idea in one sentence before drafting,** in the material's
  own terms. Then check that the title, the takeaways and the conclusion carry *that* idea,
  not a condition that enables it. #689 made "cheap checks first" its title and conclusion;
  the material centred a mode of invention (the wormhole: a long route through distant
  mathematics whose relevance can't be seen in advance), and cheap checking is only what
  makes that affordable. Louis called this dilution, not a matter of taste.
- **When we acted on the material, our experiment is the story.** Before drafting, list our
  own records that respond to it: launch briefs, handoffs, journals, results. Search the
  journal and the research charter's launches for work started because of it. A post that
  extracts advice from someone else's work, while we have run the experiment, has buried
  its lead. #690's centre is the four research lines given the "use everything" mandate,
  and what they found.
- **Show the primary sources, credited.** Where an idea enters the story (an overview, a
  launch brief, a handoff), show it: a screenshot or an exact excerpt in a figure, with
  author, venue and date in the caption. The reader should see where each idea came from,
  not take the post's paraphrase on trust.
- **Keep the instructive failures.** The arcs where a striking simplification met its
  precise cost (a 0.3% feedback set that still deadlocks 64–76% of fragments) are often the
  most informative part. Read every failure in the material before cutting any.

### 2. The reader

Name the reader and what they already know: for most posts, a programmer who knows what
a cache and a pointer are, but not bzip2's internals or the decoder's history. Write it
down as a background, the way exegenius states `[reader] knows` [X: README]. Guidance
that helps a novice can hinder an expert, so "minimise confusion" means something only for
a stated reader [X: reader-model, on expertise reversal].

### 3. The argument path

Lay the post out as a tree of steps. Each step has a claim, a method (how the section
shows it) and a motivation (why the reader should care at this point). Mark each
motivation as stated by the sources, recoverable from them, or supplied by you. A
motivation the sources never state is the one most likely to be missing, so supply it
[X: argument-plan].

- **Each section answers the question the last one raised** [E: 2464928e: "Five sections
  instead of twelve, each answering the question the last one raised"].
- **Structure by argument, not by source.** The order a source essay or a set of notes
  presents its points in is not the post's argument. A list of moves is not an argument
  either: say how each move forces the next, and show what each looked like in our own work
  (#690's levers table gives every lever a column for our research lines).
- **The opening lays out the route**, with links to the numbered sections where it helps
  [E: e98f35dd, e9cd1d08, fabb12a6, 55a8b5c5].
- **Mark the key step, the payoff and the reconnection** [X: aha-moments]:
  - the key step does the decisive work;
  - the payoff says why the chain matters;
  - the reconnection shows how an earlier idea that looked incidental bears on the goal.

  The post should state each of them, not leave the reader to assemble them.
- **Name the salient feature,** the thing about the result that is striking. The
  explanation then has a question to answer [X: aha-moments, after Lange].

### 4. The goal questions, and the transfer

Before drafting, write 3–6 questions a reader should be able to answer after reading. Give
each 2–5 key points, tagged as claim, reason, conclusion or background [X: goal-kinds].

- **Use several kinds:** at least one `motivation` question (why this approach), and at
  least one of `summary`, `structure`, `transfer` or `example`. The other kinds are meaning,
  status, justification, non-routine (where the argument departs from the obvious) and
  obvious-fails (why the obvious approach fails).
- **Write 1–2 held-out questions separately,** and don't revise against them. They
  measure whether the post teaches, rather than whether it was repaired to answer its own
  questions [X: goal-kinds].
- **The transfer question** asks the reader to apply the idea to a case the post doesn't
  cover, for example "where else in the decoder would the same fix apply?". The post's
  closing section should equip a reader to answer it.

### 5. Where a reader gets lost

Write for the reader's next uncertainty: at each point, give what this reader needs to
follow, and no more. The plan is material to choose from, not a list to cover. "A proof
plan might record ten dependencies, … while the final prose explicitly explains only the
three that are genuinely difficult for the intended reader" [X: reduction].

A simulated reader records each stuck point at one of five levels [X: goal-kinds]. Each
level has its fix:

| Level | The reader says | The fix |
| --- | --- | --- |
| `symbol` | "a symbol or term I could not decode" | define it at first use, or link it there |
| `statement` | "I could not tell what a statement's status was" | say whether it is measured, modelled, predicted or assumed |
| `step` | "I could not see why this follows" | give the step, or cite where it is shown |
| `chain` | "I followed the steps but not why they lead where they do" | say what the step is for |
| `beyond` | "I could not connect it to anything I already know" | an intuition or a worked example |

Three failures to look for [X: fragmentation-and-collapse, aha-moments]:

- **Fragmentation:** the chain is spread over sections, and no sentence states it.
- **Collapse:** everything is made explicit, so nothing stands out.
- **"Years happen in days":** one sentence closes a long chain with its steps missing.

A reader's report that something "clicked" is not evidence that it did. Judge the pass by
the answers, graded against the key points, and by the stuck points [X: aha-moments,
fidelity/README].

### 6. Check every fact against its source

The audit checks every definition, step, value and conclusion against the sources. A claim
that is false, overstated, missing a condition it needs, or credited to the wrong person
is reported [X: README, "audit"]. In a post, this means:

- every number has a source you have opened: a journal, a bench comment or a listing;
- every quotation is copied exactly;
- every link is pinned to a commit if it points at a file that may change.

The maintainer has corrected posts against the record repeatedly [E: bdf038fe "correct the
account against the record", 1bd87e5a "drop the unverified wakes-per-hour figure",
225f87bf, 50e7b243, 86c16c1b, b52b04d7].

### 7. Revise by restructuring

A rewrite gets at most a quarter more words than the version it replaces, so that repairs
restructure rather than append [X: README, reduction]. The maintainer's large revisions
shortened posts: 33 minutes to 14 [E: 2464928e], 262 lines out for 159 in [E: 340cada7],
and detail moved to a technical appendix [E: 2464928e, 54220de4, d0640e02].

## The title and the dek: fantastic news

**First: written for serious researchers and programmers** (Louis, 22 November 2026, on
"A memory gain is a gain: the change our speed-only rule nearly shelved": "that is sloppy: i
would be embarassed to share that title with serious researchers and programmers … the point
of the blog was what we found not the process theatre of our crappy rule"). This rule outranks
everything below it in this section. The delight is in the result's clarity, never in a slogan.
- **A results post is about the result.** The title, the dek, the opening and the takeaways
  state what was found: the mechanism, the measured effect and its scope. Our process (who
  proposed what, how a decision was reached, an acceptance rule, a merge that was held or
  nearly held) appears only where it changes what the reader should believe about the result,
  and then as one neutral sentence, never as the story.
- **No internal politics or anecdote.** Don't quote the maintainer's chat messages or
  instructions, and don't narrate the team's deliberations ("we reported it as holding;
  Louis replied …"). A reader outside the project can't weigh them and doesn't need them.
- **No slogans, aphorisms or drama in a title.** "A memory gain is a gain", "nearly
  shelved", "the change X almost missed" are slogans or drama. A title names the technical
  change and its measured effect, in the vocabulary a systems researcher would use.
  - **Before:** "A memory gain is a gain: the change our speed-only rule nearly shelved".
    **After:** "Admitting dense blocks to the Open kernel: a quarter less peak memory, no loss
    of speed".
- **The test:** would you put this title and opening, unchanged, in front of a researcher in
  the field or a senior systems programmer? If any part would embarrass you there, rewrite it.
- **How the rules below apply after this one:** the headline form, an extended metaphor in
  figures, approachability and round figures in the dek all still hold. They serve a technical
  title; they never license a slogan or an anecdote.

**The durable concept for every title and dek** (Louis, 9 November 2026): "imagine waking up
one morning, bright and early, the birds are chirping and as you glimpse the first rays of the
morning sun you open this mibz2 blog page and spy a wondrous thing: some fantastic news has
arrived!" The title and the dek are that moment. They announce the news with delight and
style, not a description of the method.
- **The title is a headline,** short and vivid, with an image or a turn of phrase where one
  fits. Not a label for the method ("Service threads: moving mibz2's serial work out of its
  teams") but the news ("mibz2 gets a pit crew").
- **The dek delivers the news in one polished sentence** (the band below), with the finding
  and its best figures, and the same light touch.
- **A metaphor, once introduced, is extended** (Louis, 9 November 2026). Carry it through every
  part of the post that has leeway for joyful edits: figures above all (a flow diagram becomes
  the metaphor's scene), section openings and captions. "mibz2 gets a pit crew" makes the
  block's-path figure a race circuit: the teams on the track, the service threads in the pit
  lane, the reader at the finish line. The plain technical label stays on every element. The
  metaphor dresses the content and never replaces it, and it stops short of flippancy.
- **Figures explain causes, through an analogy where one fits** (Louis, 10 November 2026:
  "rather thin on visual causal reasoning, and quite hard to access as a result … ideally
  with some analogical visual metaphors rather than just visualised data structures and flow
  charts"). Interval strips, bar charts and boxes-and-arrows show what the data is; the reader
  also needs to see why one thing causes another (why the walk stalls, why one step covers
  many rows, why a cheaper order costs more to find). For each causal step, choose an
  analogy whose parts map onto the mechanism's actors (the race track's cars, pit lane and
  finish line), state the mapping on the figure, and say in the caption where the analogy
  stops holding. This is the one place a metaphor earns its keep: in a picture, beside the
  plain labels. In prose, the mannered-prose rule still holds.
- **Truth still binds.** The joy is in the telling, never in the claim. Each figure in the dek
  is a registered result, and the body carries the scope.
- **Approachable cold, or it is clickbait** (Louis, 15 November 2026). A reader who has
  studied neither the code nor the blog must understand the title and the dek in full.
  - Name things by what they do or hold, not by our names for them: no internal shorthand,
    codenames or field names ("mibz2's Cells", "induction", "a promised slot") and no
    specialist terms the reader must already know ("Rauzy–Veech").
  - A title that makes sense only after reading the post is clickbait by construction.
  - **Before:** "Reduce, reuse, recycle: slot recycling in mibz2's Cells". **After:** "Reduce,
    reuse, recycle: hand-me-down slots for every fragment of text". It names what a slot is
    for.
- **The title is a phrase, the dek is the statement** (Louis, 15 November 2026). The title
  takes the headline's phrasal form, not a full sentence: "hand-me-down slots for every
  fragment of text", not "mibz2 reuses the slots that track each fragment of text". The dek
  states the news. Two statements in a row read flat, and the title loses its punch.
- **A post that introduces a concept is titled by the concept** (Louis, 15 November 2026,
  settling #439). The title is a headline about the notion itself. It may carry a short nod
  to why it matters, but the results that came from studying it go in the dek and the
  opening, never in the title.
  - **Before:** "The width of an induction, and how taking free steps first cuts it to a
    third". **After:** "The width of an induction: how much it must hold at once".
- **The dek's figures are round** (Louis, 15 November 2026): "30% fewer slots", "up to 15%
  less memory", not 29.7% and 14.6%. The exact figures, with their intervals, live in the
  body and its figures.
  - Internal terms are introduced in the body, after the opening has said in plain words
    what they stand for.
- **Every word of the title earns its place** (Louis, 15 November 2026, settling #427's title).
  - Substance first: the change and its object come in the first words, and each later word
    adds concrete information. No vague tail, and no restating the same idea at more length.
  - No in-medias-res jargon: no internal names (Cells, bottom slots, letter).
  - No vague substitutes for jargon either. "Read once", "record", "fragment" and "two orders"
    mean nothing without a referent, and "fragment" wrongly suggests arbitrary chunks of text.
    Name the real object (here, intervals) and let the body define it from first principles.
  - Don't reintroduce the project's setting in every title ("from bzip2's inverse
    Burrows–Wheeler transform"); the blog has already established it.
  - No slogans or mystery hooks.
  - **Before:** "Read once, stored once: one copy of each fragment's details, not two".
    **After:** "Removing duplicated interval lengths and text references". The dek can then
    explain the setting in everyday words without restating the title.

## The dek, and the sentences

**The dek (the subtitle) is a durable requirement, checked by `docs/scripts/check_prose.py`
on every pull request that touches a post** (Louis, 9 November 2026). It is one well-built,
sophisticated sentence that a reader takes in at once, with a little joy in it. It fails in
three ways:
- **A mess of overloaded fragments:** stacked clauses, colon-joined pieces, runs of numbers,
  procedural detail ("Two teams of three, fed by two threads that only prepare and finish
  blocks, beat 0.2.6 by 4.5% on ten cores with 13% less processor time. It is not the
  default."), or a garden path the reader has to parse twice ("Two dedicated threads take every
  block's one-thread chores, leaving the teams only the work they share: 4.5% faster on ten
  cores, with 13% less processor time.").
- **Childishly plain:** short primer sentences in a flat register ("We gave the chores to two
  dedicated threads, so the teams could focus on decoding. mibz2 got faster and used less
  processor time.").
- **Bland:** correct but joyless. It should spark joy, not merely inform. "We will not be shipping bland works any more." Give it a
  flourish: a turn of phrase, an image or a touch of wit that carries the finding, never a
  procedure or an apology.

- **Managerial and grey:** passes the band but you wouldn't feel joy reading it ("Hand the
  chores to two service threads and mibz2's teams get on with what they do best, decoding 4.5%
  faster on ten cores for 13% less CPU.").

- **Flippant:** joy is not jokes. A metaphor pushed so far that it trivialises the work
  ("Two nimble service threads now refuel every block mid-race, so mibz2's teams never leave
  the track and cross the line 4.5% sooner on 13% less fuel.") fails as surely as a grey one.

What passes, under the headline "mibz2 gets a pit crew": "Handing each block's serial steps to
two dedicated threads gives mibz2 a rare double win, decoding 4.5% faster on ten cores with 13%
less CPU." It sparks joy and stays serious. The delight comes from the result itself (faster
*and* cheaper) told with assurance; the headline may carry a light image, and the dek states
the news plainly and well.

**The band** `check_prose.py` enforces, so neither failure can ship:
- one sentence, of 16 to 28 words;
- at most one internal break (comma, colon, semicolon, dash or parenthesis);
- at most two figures;
- Flesch reading ease from 35 to 70: below 35 is dense, above 70 reads as a primer.

Joy can't be measured, so a reader judges it and records useful findings; this does not hold publication.
Defensive caveats ("it is not the default") never go in the dek. In the body, frame them as
what comes next, not as an apology.

**The body, sentence by sentence.** `check_prose.py` also reports every sentence of more than
25 words, or with a load (breaks plus figures) of 5 or more. The target is at most 15% of
sentences flagged. It is reported, not yet a gate, because the existing posts sit at 25–31%.
Split an overloaded sentence, or move its numbers into a table or a figure; don't shorten it
into a primer. Write with the same polish and life as the dek: sophisticated, never
mind-numbing, never dumb.

## The opening

**Don't start in medias res, and don't continue in it.** The main failure of a drafted post
is not a bad first paragraph. It is assuming, all through the post, background the reader
can't reasonably have: a term from the journal, a number whose total is never given, a
figure whose axes measure something not yet explained. The maintainer calls it "death by in
medias res" [E: the maintainer, 2026-11-07]. It applies to every section and every figure:
each must be followable by someone who has read only what comes before it in the post. The
key-facts audit below is how to check it.

A results post opens on the result. The opening's first paragraph never tells how a decision
about the work was made, and never quotes the team or the maintainer (see "First: written for
serious researchers and programmers" above).

Open in this order:

1. **What the thing is,** in plain words, and **why it matters to the decoder**: what
   stage it is, what share of the time it takes, what depends on it.
2. **What was found:** the result and its scope, in a sentence or two.
3. **How it was found,** and the route through the post.

**The key takeaways land first.** Before drafting, write the simplest correct explanation
of the result (two or three sentences) and the key takeaways. The opening gives that
explanation, and the takeaways appear in the opening or section 1 at the latest, caveats
included. They are never held back for a later section, leaving the reader unsure in between.
Later sections show how each takeaway is known. (Louis, 9 November 2026; reviewed by
the blog board's review stage (`frontier/README.md`).)

The opening also settles, in a sentence each, anything its own claims make the reader
wonder about: why the mechanism costs anything, what a named sample or machine is, how its
figures fit together (see the key-facts audit below).

The evidence:

- "a conventional opening paragraph" [E: 41dc44fc]. Before: "Julian Seward wrote bzip2,
  first released in 1996, …". After: "In 2001, Julian Seward, the author of bzip2 and the
  original designer of Valgrind, was working at Microsoft Research in Cambridge. That year
  he presented a paper … on what it costs to undo the Burrows–Wheeler transform (BWT)
  that bzip2 is built on."
- "the opening says what it covers, without process talk or filler" [E: 99e38b8c].
- "rewrite the P87 post around the problem" [E: b69a706e].
- "section 1 builds the transform before naming it" [E: 18ec8135, 33ff3ce6, 5d1794f9,
  bd734ea5].
- A follow-up post can open from where the last one left off, linking it, without
  re-introducing mibz2 [E: 920b77f1]. It still says what this post is about before it goes
  into detail.
- **A follow-up post grounds the reader before it builds** (Louis, 10 November 2026, on
  the Rauzy–Veech post: "the reader would be like 'wait wtf is MONODROMY?', and there is no
  link back to prior posts"). Its first paragraph names the earlier post, links it, and says
  in a sentence what that post established. Then it recaps, in a short paragraph each, every
  idea from earlier posts the result depends on (for an inverse-BWT post: what the BWT is,
  what the table and LF are, what a run is), linking the post that works each one through.
  A reader arriving from a search must be able to follow the opening without opening a link.
- **The key ideas' aha moments come in the opening; the middle deepens them** (Louis,
  10 November 2026, citing the exegenius protocol). Before drafting, list the three to six
  ideas a reader must grasp, in the order the argument needs them. The opening states each
  simply, with its mechanism, before its numbers: a results-first opening that leaves the
  reader to infer the mechanism is the withheld state this rule exists to prevent. Each
  section then takes one idea deeper, with its worked example, its evidence and its limits.
  A section that introduces a conclusion the opening didn't state is a finding: move the
  conclusion up. And the opening is not a full summary that the sections repeat; it states
  each idea once, and the sections add to it.

### Why the reader cares, then the answer, then the reader's next question

These rules are adapted from the Observer's account
(`docs/team/archive/SPEC.OBSERVER.md`, "The account" and
"Writing"), which is written for a reader who hasn't been following the team. A blog reader
hasn't either. The account's status and "who is awaited" parts don't carry over to a post.

- **Lead with why the reader should care, then the answer,** before any mechanism, table or
  fine detail. For example: "more threads stop making the decoder faster, and the reason
  says what to try next", then what the reason is. The opening order above says where these
  go; this says that the reader's stake comes before the post's machinery.
- **Head the sections after the opening with the reader's next question,** in plain words,
  where a question fits: "Why would more blocks at once slow each block down?", "What will we
  try next?". Each section then answers the question its heading asks. A heading that states
  a result ("What the census found") is still fine where no question reads naturally.
- **No codenames, item labels or IDs in the prose** unless explained where they appear: a
  journal's E4 or H1, a comment ID, "compact30", "the i9 run". Name the thing instead, and put
  the IDs in link targets, as the spec says: "The IDs live in the link targets, not in the
  sentences."
- **Read it as the reader would before publishing,** with the spec's check adapted: someone
  new to the project follows it without the journal; the opening says what was found; the
  purpose of the work is clear; the reader can tell what happens next; and no term, codename
  or ID is left unexplained.

## Understanding before mechanism

The maintainer's review of the first Huffman post [E: the 2026-11-05 Huffman post, revised
after its review] found a reader "dumped into fast flowing routines with no understanding
set out in advance, nor eased in". These rules come from that review.

### The title's subject comes first

The maintainer's second review of the Huffman post [E: 2026-11-05]: its title was about the
bit buffer, but the opening was background about bzip2's layers, and the bit buffer was
first explained in section 4. Asked where to start reading, a fresh reader (another model)
said "section 2". By construction, the reader could not know what the post was about until
far in.

- **The first paragraph says, concretely, what the title's subject is.** Not where it sits,
  not its history: what it physically is. For example, "a small holding area for bits read
  from the file but not yet decoded: in mibz2, one 64-bit integer". Then say why the post is
  about it.
- **Section 1 shows the core mechanism working,** on a small example: a worked example, an
  interactive figure where one helps, and the real code's few lines. Background (the format,
  the pipeline, where the stage sits) comes after the core, unless the core can't be stated
  without it.
- **Order sections by what the reader needs for the claim,** not by the order of the
  system's pipeline.
- **The "where would you start?" test.** Ask a fresh reader, a subagent or another model
  given only the post, which section to start reading at and what each section is for. If
  the answer isn't "at the top", the core is buried. Restructure until it is. Never answer
  this by adding a reading guide.
- **No forward references for things the reader needs now.** If a later section explains a
  term, say what it is in place, in a clause, and point ahead for the detail.

### The key-facts audit (do it on every draft)

Before revising, write down the facts and connections a reader needs to follow the post's
claim, in the order the argument uses them. The scope is the whole post, not the opening:

- **every term,** including the project's own names for things (in a post about parallel
  decoding: a block and why blocks decode independently, a team, its leader and helpers, the
  T-vector, the knee, the cooperative inversion, MTF, RLE1 and the CRC, "planned tables");
- **every number's denominator:** a share of what, a rate of what, a ratio against what;
- **every named thing:** a machine, a sample, a release, a plan, a run;
- **every figure's axes and marks:** what each axis measures, and in what unit.

For each:

1. **Background or not?** Assume a general computer-science grounding: registers, memory
   and caches, compilers, bits and bytes, what a lookup table is. Don't assume the domain:
   bzip2's layers, Huffman decoding's details, the BWT, MTF, store-to-load forwarding, our
   own terms. Anything not background has to be explained.
2. **Where is it first established?** Record the section and paragraph. A fact the
   introduction's claims depend on must be established in the introduction or section 1,
   not two or three sections in. Readers drop at the first claim they can't follow.
3. **Does the introduction raise a question it doesn't answer?** Check the intro's own
   numbers against each other. For example, a stage that is a tenth of the decode got 13%
   faster, which predicts about 1.3%, so how did the decode get 2.7% faster? Resolve each
   such ambiguity in the introduction, even if only in one sentence pointing ahead.
4. **Is it explained, or merely named?** Saying "the block's Huffman tables" names a thing.
   Explaining it says what it is, why it exists and how it is used.

Put the audit table (fact, background or not, where established, verdict) in the PR body.
Fix every "assumed" and every "late" before publishing.

### Building the reader's model

- **Explain the domain before the routine.** Lay out what the data is and what each stage
  does before the post zooms into one loop. If the post is about one stage of a pipeline,
  first show the pipeline and what flows through it.
- **Every process or structure gets a diagram,** and the central idea gets a worked
  example small enough to follow by hand. A post about Huffman decoding shows a toy code
  being read before it shows a lookup table.
- **Dense prose without visuals is a failure mode** (Louis, 9 November 2026). When a
  passage carries a comparison, a set of numbers, a structure, a sequence or a trade-off,
  the substance lands faster as a figure, with prose leading into it and drawing the point
  out. Read each section of the draft and ask whether a figure would carry it better.
  - **Results:** a chart of the ratios with their intervals, the reference line at 1 and
    "registered" against "reported, never judged" marked.
  - **Architectures:** a before/after diagram of who does what.
  - **Trade-offs:** speed against CPU or memory, on one figure.
  - **Timelines and sequences:** a timeline or a swim-lane.

  A paragraph that lists four or more numbers, or walks through a structure in words, is
  the signal. The figure doesn't replace the explanation; it is what the explanation
  points at. The key takeaways in particular should each have a visual where one helps
  them land, and early.
- **Prose, not bullets, for explanation.** A bullet list strips out the connecting words
  ("because", "so", "then") that carry an explanation. Use bullets only for parallel,
  self-contained items whose concepts the reader already has: results, rule clauses, a
  list of files. Never use them to introduce concepts or to describe a sequence of work.
  For steps in order, a numbered list is fine once each step's terms are known.
- **Our own jargon is never self-explanatory.** Names from the journal ("binding census",
  "room walk", "compact30", "teams") are defined in plain words at first use, or replaced
  by what they mean. Defining a term the reader doesn't need is worse than describing the
  thing instead.
- **The small version before the real one.** Introduce a mechanism on the toy example
  first, with every case worked through: the whole table, a trace of it running. Then scale
  it to the real thing, saying what changes and why (its size, its limits). The real
  mechanism's special cases come last, each motivated by the scaling that creates them.
  Never introduce them in the abstract. The Huffman post's lookup table is shown first as
  the toy code's eight rows and a four-lookup trace. Only after that comes mibz2's 1,024
  entries, why ten bits and not twenty, and the two kinds of entry ten bits can't settle.
- **An interactive figure explains itself.** Before the reader touches it, a lead-in says
  what it shows and what one press does. Inside it, the symbols' key sits next to the
  data, and each state says in words what is happening and why: "The buffer now starts
  with 110. That is C's code, and no other code begins this way". The button names what
  it will do ("Read A: shift out 1 bit"), and a counter says "Step 2 of 5". A panel of
  values with no narration is not enough: the reader can't tell what changed or why. Test
  it on a fresh reader, who looks at the figure alone and says what the next press will
  do and why.
- **Pace check.** In the simulated-reader pass, ask of each of the first three sections:
  where would a reader feel rushed or lost? Fix that by adding the missing step, not by
  apologising for it.

## Plain statement, not mannered prose

Its counterpart is the `register` skill (`.claude/skills/register/SKILL.md`): plain must not
mean blunt. Use the exact term ("a binary target", not "a yes-or-no target"), join sentences so
the reader sees how facts relate, and narrate an opening rather than listing it (Louis, 24
November 2026).

Every draft gets a de-slop pass with this instruction, from Anthropic's prompting guide
([Prompting Claude Fable 5.1, "Writing density"](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/prompting-claude-fable-5-1)),
quoted verbatim:

> Mannered prose substitutes metaphor and flourish for direct statement. Instead of "a
> parameter worth varying," the mannered writer produces "a dial worth turning." Instead of
> "this point still matters," they write "this point earns its keep." The phrases exist to
> display the writer, not to convey the idea, and readers can tell. That is why mannered
> prose irritates: it makes the reader work harder so the writer can perform. It is also
> imprecise. Metaphors drag in connotations the writer did not choose and cannot control.
> The fix is to say what you mean. When a literal phrase is available, use it.

In practice, read the draft for any phrase that is a figure of speech where a literal
phrase exists, and replace it. Then read it for the tics listed in
[declauding](https://github.com/oaustegard/claude-skills/releases/tag/declauding-v0.13.0)
(Louis, 10 November 2026: "'carrying' is blatantly Claude"). The ones our drafts have shown:
"carry"/"carries" for "holds" or "has", "land(s)" for "arrives" or "appears", "surface",
"load-bearing"; a question heading that teases instead of naming its topic ("Why does a
Lyndon tree appear?" becomes "The Lyndon tree"); a negation-first reveal or "not the whole
story" set-up; a colon reveal ("What is new is the route:"); an aphoristic closer ("A new
representation was an opening, not an immediate win"); a bold staged lead-in ("**A
correction came the same day.**"); a rhetorical question answered at once; and an abstract
noun as the subject doing the work ("The cells representation applies that distinction").
The fix for each is the same: a real subject, the plain claim, and stop. Examples: "peels off the layers" becomes "undoes the
steps"; "the lever" becomes "the change"; "a hand-over sits on the chain" becomes "the
next step waits for it". The same guide's companion rule
([Prompting best practices](https://platform.claude.com/docs/en/build-with-claude/prompt-engineering/claude-prompting-best-practices),
"Control the format of responses") backs the bullets rule above: write explanation as
flowing prose in complete paragraphs. Keep lists for truly discrete items, and never write
a series of short bullet points.

### Unpacked, not compressed

Compression is slop too: a sentence so self-contained that the reader can't get into it.
It packs a fact, its cause and a list of consequences into one clause chain, and it answers
questions the reader hasn't asked yet, in an order they can't follow. It reads as
satisfied with itself, and a reader finds it frustrating. The Huffman post's draft had:

> Ten bits hold most of bzip2's codes but not all, since a code can be up to 20 bits long,
> so an entry says one of four things.

The rewrite unpacks it. First, why a table at all, on the toy code. Then why mibz2 peeks at
ten bits and not twenty: a 20-bit table would be 4 MB, and the nearest cache holds tens of
kilobytes. Then that most codes fit in ten bits, so most entries name one or two symbols.
And last, the two other kinds of entry, each in its own sentence with its reason. Signs of
a compressed sentence:

- "since … so …" chains;
- "one of N things" followed by the N things in a run;
- a number or limit stated before the reader knows why it matters.

The fix is one idea a sentence, in the order the reader needs them, each case after the
reason it arises.

### A précis is not an explanation

The worst failure is a paragraph that looks like an explanation and can't be followed. It
names each moving part of a mechanism in a sentence apiece, in the mechanism's own terms,
before the reader has a picture of any of them. It reads as thorough, but it is a skimmed
summary of an exposition that isn't there: it gives no example, no state before and after,
and no reason for any move. Louis called the Rauzy–Veech post's draft "toxic" (10 November
2026):

> We wrote an experimental kernel … that never walks the rows. It works on the intervals.
> Each step compares the last interval of the runs' order in the last column with the last
> interval of their order after LF. It takes the shorter one's length off the longer one,
> and gives the shorter interval a longer word to cover the rows removed. …

Every clause is true, and no reader can carry out a step from it. The rewrite followed one
concrete case through one step: a tray of 6 rows and one of 4 landing on its end. It said
why those 4 rows can be deleted: nothing else lands there, and the paths through them are
predictable. It said what the shorter tray gains in exchange. Only then did it name the
technique, and point to the section where it is worked by hand.

- **The test:** if a paragraph describes a procedure, could a reader do one step of it,
  on a tiny input, from that paragraph alone? If not, either make it followable or cut it
  to the outcome and its cause, and say where the procedure is worked through.
- **Signs:**
  - a sentence per moving part, each naming objects not yet pictured;
  - "it compares … it takes … it gives … it records …" in a row;
  - the technique's name as the paragraph's last word, as if naming it explained it.
- **The fix:** build on a picture the reader already has (a figure just shown, a running
  example), then give one concrete step with numbers, the reason for each move, and what
  changed. Numbers that follow (costs, rates) are arithmetic the reader can check.
- **Where a formal statement exists,** give it in full and annotate it (below, "An
  annotated formal frame"), rather than paraphrasing it into prose that keeps its
  vocabulary and loses its content.

## The house rules

### Voice and register

- **Speak of mibz2, we and our;** never "your decoder" [E: 56d5fffc, 4caf33e5]. Before:
  "Your current T-vector is 3.6 MB." After: "Its T-vector for that block is 3.6 MB."
  Before: "So Claude wrote a census program". After: "So we wrote a census program".
- **The agents' work is reported as the project's.** Name an agent only where the
  post is about the team (the Meta posts), and there in the maintainer's own voice, "I",
  with British spelling [E: 648c84e5]. No AI attribution anywhere.
- **No hype and no filler.** Plain verbs, and no "remarkable" or "the discovery that
  changed everything" [E: 443ce9ad]. Before: "And the results were remarkable." After: "It
  found more structure than the theory alone guarantees." "That's a major step forward."
  was deleted.
- **Narrow a claim to what was measured** [E: 54220de4: "'the work hasn't grown' is
  narrowed to retired instructions"; e98f35dd: "barely moved" becomes "hardly changed";
  9ea858aa: "stated as not yet a decoder figure"].
- **No process talk.** Don't narrate the project's own steps (frozen, isolated, prepared,
  selected for protocol design) [E: 882cfd70]. Before: "The diagnostic is built, frozen and
  checked, and the capture on the i9 comes next." After: "The measurement comes next." No
  byline [E: 13e98548].
- **Short sentences, one idea each, in British spelling.** The posts use bold lead-ins
  for list items and for the key sentence of a paragraph [P].

### Titles and headings

- **A plain title that names the subject:** no teaser question, no codename, no emoji
  [E: 443ce9ad, c0e02b94, 730f6511, 8304f823, 1b223368]. Before: "What on earth have we just
  discovered? 🧊". After: "Compact navigation tables for the inverse BWT: early findings".
  Before: "The job is ready. Where is the worker?". After: "Block dispatch in mibz2:
  mutexes, futexes and the scheduler". Before: "Compact30: a smaller table wins with four
  workers". After: "A smaller inverse-BWT table wins with four workers".
- **The title fits the social card whole,** and so does the dek [E: d68359a8, 8304f823].
- **The address matches the title** [E: 1b83630c]. Once a post is published, its address
  and title stay [E: 2e449d5f "The address is kept, since the post is already published";
  48463f89 restores a title].
- **Headings say what the section shows** [E: 2e8f8757, 443ce9ad]. Before: "The discovery
  that changed everything". After: "What the census found". Before: "The four-worker
  reversal". After: "Timing the walk on one core and on four". Sections are numbered,
  `## 1. …` [P].

### Terms, links and examples

- **Define a term at its first use,** in the sentence that uses it [E: 842c0223, 8304f823,
  340cada7]. Before: "Memory-controller traffic also rises". After: "Traffic at the memory
  controller, between the processor and main memory (DRAM), also rises". Before:
  "Compact30 stores …". After: "Compact30, named for the thirty rows it packs into each
  64-byte record, stores …". Replace a counter's name with what it counts
  [E: 842c0223].
- **Show the thing, then name it** [E: 33ff3ce6 "The rotations are built and sorted before
  anything is named"; bd734ea5 "names C and T only once the decoder needs them"].
- **Link code where its readers look:** a public, documented item of the crate (a `pub`
  struct, function or module) links to its docs.rs page, at the version the post is about
  (`https://docs.rs/mibz2/<version>/mibz2/...`). A private item, a `pub(crate)` one or a
  specific line of code links to the source on GitHub, pinned to a commit [E: the
  maintainer, 2026-11-05].
- **No reader starts in the middle.** Before a post ships, run the `link-and-gloss` skill
  (`.claude/skills/link-and-gloss/SKILL.md`, with `docs/scripts/link_audit.py`): every term,
  result and earlier piece of work links to the post that explains it at first use, and context
  the argument doesn't need goes in a fleuron gloss beside the line (Louis, 24 November 2026).
- **Link at first mention,** to the earlier post, the source file or the journal, with
  commit-pinned links to files that may change [E: 54220de4 "links at first mention",
  842c0223, 99e38b8c, 0be765db, 9942497d]. Credit the source of an idea or a presentation
  [E: db1b10c1, a7ce8ab0].
- **No commit hashes in the text** (Louis, 10 November 2026: "don't include sha commit
  hashes in the post, linking them is one thing but it's bizarre. Use PRs and aim for human
  readability"). A pinned link keeps its hash in the link target; the words say what it is
  ("the research journal", "the code", "#351"). Refer to work by its PR or release.
- **Project names are defined or left out.** A release ("mibz2's 0.2.8 release"), a
  benchmark file ("an 11.9 MB extract of a Wikidata dump that decompresses to 210 MB"), a
  method's internal name ("run records": "a list of the block's runs") each get a clause at
  first use, and one thing keeps one name throughout. An agent's name stays out of a
  research post entirely (see "The agents' work is reported as the project's").
- **Close the openings for misreading** [E: 27a6b3e1]. Before: "The transform turns them
  into nnbaaa and the number 3". After: "The transform doesn't shrink them: it reorders
  them into nnbaaa and records the number 3."
- **A lead-in says what the table or figure shows** [E: da9c03d7]. Before: "His first
  table gives the memory:". After: "How much memory each algorithm needs for a 10⁶-byte
  block:".
- **Give an intuition before the mechanism,** and a small worked example before code
  [E: 54220de4 "walks a three-row example before any code", "first says what instructions
  per cycle feels like, marks the figures as made up"; 765c3762, db1b10c1, 5332e31b].
- **Ask the reader for something they can do** [E: 085c98c5]. Before: "Imagine bzip2
  compressing the six bytes `banana`." After: "Suppose you want to compress the word
  `banana` with bzip2."

### Figures, tables, maths and code

- **Figures are inline SVG** in the blog's figure style, never images of diagrams or
  text art [E: 145582ae "each a framed figure (blog.css) that follows the site's light and
  dark schemes, in place of the Markdown tables and text diagrams"; 518eab5b, 87e60c48;
  26 figure commits in all]. A figure that an outside model (ChatGPT, say) drew in a response
  is a draft: it is described, not committed, and redrawn here, improved where it can be
  (`docs/team/EXTERNAL-DIAGRAMS.md`). The form is:

  ```html
  <figure class="bf-fig">
  <p class="bf-title">What the figure shows</p>
  <svg viewBox="0 0 720 H" role="img" aria-label="The figure in a sentence">…</svg>
  <figcaption>What to read from it; whether it is measured or conceptual.</figcaption>
  </figure>
  ```

  - **A figure shows a real structure, never a grouping of the prose's labels.** A grid of
    the post's own headings, a funnel of its stages or a number line with two labels
    classifies the prose and adds nothing (#689). Draw the structure the argument rests
    on: the proof's dependencies, a chain of results with the cost each one broke on,
    which buffer each change lands in, measured footprints against the cache share. The
    test: if the figure could be rebuilt from the post's headings alone, it isn't one.
  - **Keep the `<svg>` on one line,** so Markdown leaves it alone.
  - **Colour comes from the `bf-*` classes** in `assets/stylesheets/blog.css`, never from
    hex values. Each class has a light and a dark value. The text classes are `bf-ts`,
    `bf-t`, `bf-tm`, `bf-t-strong` and `bf-ttiny`. The shapes are `bf-card`, `bf-card-hi`,
    `bf-cell-hi`, `bf-slot`, `bf-pill-ready` and `bf-track`. The lines are `bf-arrow`,
    `bf-rule` and `bf-cut`.
  - **Research-flow forms** draw who works, who waits and how a result passes on: `bf-rf-lane`
    (work in progress), `bf-rf-bead` with `bf-rf-glint` (a publication), `bf-rf-wait` (idle or
    blocked), `bf-rf-barrier`, `bf-rf-run` (an experiment on hardware), `bf-rf-pass` (a result
    taken up elsewhere), `bf-rf-lobe` with `bf-rf-vein`, `bf-rf-ray` and small cells (one
    inquiry's stages), `bf-rf-sprig` (feedback that changes an inquiry) and `bf-rf-chip` (a
    label), each coloured by a modifier `bf-rf-1` to `bf-rf-4`. They are drawn as glass: tubes,
    beads and lobes filled with per-colour gradients whose stops take `bf-rf-stop` classes, with
    a sheen and a slight glow, in the visual language of the post's artworks. Use the `Glass`
    class in `docs/scripts/figures_research_flow.py` for the gradients and shapes rather than
    flat fills; the physical research glider post's graphical abstract is the worked example.
    Don't tint a figure's background to make it look richer.
  - **Width:** the figure is 720 units wide and scales down on a phone. Keep labels few,
    and not much smaller than 11 px.
  - **Draw the real mechanism,** with the decoder's own names and numbers.
  - **The caption says** whether the figure is conceptual or measured
    [P: "Conceptual timing, not measured values."].
- **An annotated formal frame.** When the work rests on a formal theory, state it formally
  and translate it line by line: black definitions and equations, each with a coloured
  note on what it means here, on the post's running example. The markup is
  `<figure class="bf-fig bf-formal" markdown>`, with one `bf-fstep` per line and a
  `bf-fbody` and a `bf-fnote bf-c-<colour>` in each (blog.css; two columns, stacked on a
  phone; KaTeX inside). Check every formula against a primary source and cite it in the
  caption, and say where the post's case departs from the classical one. Louis asked for
  this frame after the Rauzy–Veech post dropped ChatGPT's annotated synthesis
  (10 November 2026): it frames the whole undertaking, and a post that relays such
  material keeps the approach, redrawn and checked, not only its facts.
- **A process gets a figure that moves.** When the prose describes a process with verbs of
  motion (a path *visits* and *returns*, a word is *cut*, a cursor goes *down* and comes
  *back up*), a still picture of the end state leaves the reader to animate it in their
  head. Give the process a stepper (`.bf-stepper`, `blog.js`): Back, Play, Next and a
  slider, the state drawn at each step, and one sentence per step saying what is looked at,
  what is chosen and why, and what happens next. Teach one reading at a time: the rule on
  a tiny case, then one middling case, then the whole. Keep the static figure as the summary
  for after the stepper, and give the stepper a static fallback without JavaScript. Drive
  every step in Chromium and check for script errors before publishing. (Louis, 10 November
  2026, on the Rauzy–Veech post's Lyndon figure, after ChatGPT's walkthrough of it.)
- **A stepper's frames move; they never just swap.** A frame that replaces the last one at
  once makes the reader find what changed. Animate each frame in from the one before, in SMIL
  inside the frame's own `<svg>`, so the eye follows the change (Louis, 24 November 2026: "much
  less jumpy. Makes it easier to mentally follow what's going on"). This holds for every
  stepper, whether its frames are written in the page (`data-model="frames"`) or drawn by
  `blog.js`.
  - **Animate what changed, and only that.** A line or arrow that is new draws itself, with
    its arrowhead appearing as it arrives. A shape that changes size or proportion morphs from
    the last frame's shape (`<animate attributeName="d">`). A point that moves slides from its
    last place. New labels and new rows fade in after the thing they label has arrived.
    Anything unchanged stays still.
  - **One order, short and eased.** Stagger new elements in reading order, about 0.1–0.2 s
    apart. Ease each one with `calcMode="spline" keySplines="0.4 0 0.2 1"`. Finish the whole
    frame within about 1.5 s, well inside Play's 2.6 s step.
  - **The end state is the frame.** Every animation uses `fill="freeze"` and ends exactly on
    the static drawing, so a reader who stops at any step sees the same figure as before. The
    values are not animated through intermediate numbers.
  - **The runtime is already there.** `blog.js` restarts a frame's timeline each time it is
    shown (`setCurrentTime(0)`), whether by Next, Back, Play or the slider. For a reader who
    asks for reduced motion it shows the last state at once. Elements start hidden
    (`opacity="0"`) only inside an animated group.
  - **The helpers.** `docs/scripts/figures_halving_the_single_row_steps.py` has `fade`
    (appear at a time), `drawn` (a path that draws itself, with its arrowhead set as it lands)
    and the morph and slide patterns. Copy them rather than writing new ones.
  - **Check it moving.** Capture each frame mid-animation (about 0.3 s after Next) and at rest
    (2 s), and check the reduced-motion end state. Don't record the animation.
- **A figure with several readings teaches them one at a time.** The Lyndon figure first put
  the tree, the suffix ranks and the Lyndon table on one canvas, and a reader could not see
  which row answered which question. Start with the rule worked by hand on the highlighted
  example, then the structure it builds, then each overlay as a shortcut or a second
  question, each named as such.
- **A hard figure from a source is worth redrawing,** with what made it hard fixed. The
  Rauzy–Veech post redrew Crochemore and Russo's Lyndon table (p. 7): nested boxes and a
  row of numbers became bars with the split marked and the suffix ranks added, so the
  reader can see why each part splits where it does, and what each table entry is.
  Recompute every value, and cite the page.
- **Tables** have numbers right-aligned (`---:`), units in the header, and a lead-in
  sentence [E: 9c4d2572, 7474ac78; P].
- **Maths is set as maths** with KaTeX: `$x$` inline and `$$…$$` displayed. Never use
  `<sub>` or Unicode subscripts in code [E: 882cfd70, e9cd1d08, a849ad9a, a7ce8ab0].
- **Code** is short and abbreviated with `...`, linked to the file at a pinned commit.
- **Assembly** is quoted exactly from an archived listing, named with its compiler and
  commit, and followed by a table saying what each instruction does [P: the compact30
  constructor post].

### Ornament: "Playing the hand you're dealt" as a precedent

The Thomas Murphy conversation post is the blog's best-looking post (Louis, 24 November
2026). Its devices may be reused, but **it is a precedent for judgement, not a template.**
No device is required in any post, and a post may invent its own.

**An ornament belongs to one word or one moment.** Every device in that post is attached
to a particular term, link or line. None of it is in the page's frame: headers, headings,
cards and footers repeat on every page, so ornament placed there repeats too and reads as a
costume (Louis, 24 November 2026: "if you use sort of manuscript style without thought, it
becomes very like ugly"). If a device would look the same wherever it was put, leave it out.

**Keep attention with asides, not with longer prose.** The post is Baroque on purpose.
Instead of stopping the conversation to explain something, it puts the explanation beside
it, in short fleuron paragraphs in a different literary voice. The reader can take an
aside or skip it, and the change of voice and ornament keeps the page lively where a
paragraph of definitions would lose them. The argument's prose stays plain; the asides are
where the colour goes.

The devices, and when each is used:
- **A fleuron link** (`❧ link ☙`, in a decorative face) marks a reference the reader needs
  in order to follow. The face is chosen because it is beautiful in that place, not
  because it is striking.
- **Link the document itself.** A term the reader can't be expected to know, because the
  conversation starts in the middle of things, links to the thing it names: MODE.md and
  MODE.RATIONALE.md, not a definition of "modes". This rule holds in every post,
  ornamented or not.
- **A gloss** (a fleuron, then a short paragraph in italic serif with the term in small
  capitals) gives context where a footnote would otherwise go. It sits beside the line it
  explains, so the reader doesn't lose their place. A gloss is in the editor's voice, which
  may be a little old-fashioned: the agents' message board described as missives, summons
  and vigil. That voice belongs to the glosses only. The source material and the argument
  stay plain, and "Plain statement, not mannered prose" still applies to them. An
  old-fashioned word is acceptable where it says the plain thing; a metaphor that stands
  in for the claim is not.
- **A Compendium of Links** closes a post that cites many sources. Every link in the post
  is numbered where it appears and gathered at the end under an illuminated heading: each
  entry with the title, the host, and a sentence or two saying what the source is and why
  it matters here, with a link back to where it was cited. A pile of URLs becomes a reading
  list the reader can browse afterwards.
- **Blackletter** adds emphasis the original didn't have. Use it on a word or a short
  phrase, never on a title or a whole sentence.
- **Blackletter acts out its word.** Each blackletter word gets a treatment made for it,
  taken from what the word means or names, the way the Murphy conversation's "no going
  back" is ice and "@geogristle" is the lime of his dragon. A stock colour on every word
  (one dull red, one plain ink) is the low-effort version, and Louis rejected it (24
  November). The halving post's set shows the range:
  - "fewer than one" A press is in the N64 A button's blue, and its "one" is half filled;
  - *anthyphairesis* is red-figure ware, terracotta out of black slip;
  - Theaetetus's *powers* is gold leaf with a slow sheen;
  - a measure that decodes "nothing" has hollow letters;
  - "every" takes the figures' letter inks, one per letter.
  - in "What else moves together", the rules that judge candidates "referee" in a referee's
    striped shirt (solid letters on a softened stripe patch, since outlined blackletter is
    illegible at body size); the failed candidates "squeezed" one notion, so the word is
    squeezed to three-fifths of its width; "together" bobs, every letter in lockstep.

  Write a new treatment as an `il-bl-…` class in `illuminated.css`, beside these, with a
  slate version and no motion under reduced motion. Plain `il-black` is for a hinge word
  whose meaning gives nothing to draw on. A rubric (`il-rubric-head`) is vermilion under a
  lapis initial edged in gold, the scribe's pairing.
- **Colour and glow** vary from one accent to the next by choice: a glow here, a deep red
  there. Keep a glow tight, a few pixels with a dark edge, because a diffuse glow blurs the
  letters.
- **Neighbouring links** in one passage may take different colours, so they read as
  separate links.
- **Code words** (commands, flags, identifiers such as the `/teamwork` and `/swarm`
  commands) stay monospace, whatever is decorated around them.
- **Creatures** are traced from manuscripts at full resolution
  (`docs/art/bestiary/traced/PIPELINE.md`, "Detail Pass"), never drawn freehand or
  enlarged from a low-detail trace. They may be placed by eye and for play, without each
  one needing a reason. They must never cover text, and they must work at 390px and in the
  slate theme.
- **Animation** (SVG and SMIL) is craft: worth time to get right, or not worth doing.
  Respect `prefers-reduced-motion`.

**The markup.** `assets/stylesheets/illuminated.css` has these devices for a Markdown post.
None of them applies unless the post writes its class, and its fonts download only on a
page that uses them.

| Device | Markdown |
| --- | --- |
| Fleuron link | `[MODE.md](url){ .il-ref }`; neighbours take `.il-c1` to `.il-c5` |
| Neighbouring plain links | `[#160](url){ .il-ink .il-c1 }`, `[#161](url){ .il-ink .il-c2 }` |
| Gloss | `<aside class="il-gloss" markdown>**The BEAM** is …</aside>`; a term may link to its source, `**[Cocycle](url)**`, and keeps the gloss's colour. After a list or inline maths, put the opening tag, the text and `</aside>` on lines of their own, with blank lines between, or the gloss is read as a paragraph |
| Blackletter | `<span class="il-black">…</span>`; made for its word `il-black il-bl-…` (`il-bl-abtn` + `il-bl-half`, `il-bl-redfig`, `il-bl-leaf`, `il-bl-hollow`, `il-bl-every`); red with an edge `il-rubric`; warm halo `il-gild` |
| Tight glow | `<span class="il-glow">…</span>`, `il-glow-ember` |
| Creature | `<img class="il-beast il-beast-r" src="…/bestiary/….svg" alt="">` (`-l`, `-c`) |
| Fleuron rule | `<p class="il-rule" aria-hidden="true">❦</p>` |
| Compendium | the post's last heading, `## <span class="il-cap">C</span>ompendium of <span class="il-cap">L</span>inks { #compendium .il-compendium }`, with each source a footnote: `[^beam]` in the text, and `[^beam]: [The BEAM](url) <span class="il-host">en.wikipedia.org</span>`, then a blank line and the description indented four spaces |

**Check:** read the page and point at each ornament. Say which word or moment it belongs
to, and why it is there rather than somewhere else. Remove any ornament that can't be
answered for.

### Structure, length and the frame

- **One line of argument.** Detail that isn't on that line goes to a technical appendix
  (`…-notes.md`), nested under the post in the navigation [E: 2464928e, 54220de4,
  7125bccb, d0640e02].
- **Length:** posts run 7–15 minutes at roughly 250 words a minute. Above that, the post
  is usually two posts, or a post and an appendix [P; E: 2464928e].
- **The close** gives the argument's chain in a few steps, says what happens next, and
  states the general lesson in one or two sentences [E: e98f35dd "closes on the argument's
  chain", 6d6324f8 "what comes next"]. Don't end on the same line every post
  [E: 3e9d82e2].
- **The footer:** `---`, then `**Sources:**` or `**Research records:**`, with
  commit-pinned links [P].

### The header and the cards

**No redirects, ever** (Louis, 25 November 2026). When a page's URL changes, move it: never add a
redirect, a moved-page stub or a meta refresh at the old path, whoever asks. Only Louis can ask
for one; see CLAUDE.md, "Site URLs: no redirects, ever".

Every post has the same front matter and hero block [E: 08fb7ae1; P]:

```markdown
---
title: "The title"
image: assets/social/blog-YYYY-MM-DD-slug.png
description: "The dek, word for word."
---

<div class="post-hero" markdown>

<div class="post-hero-text" markdown>

[mibz2 · Research blog](index.md)
{: .post-kicker }

# The title

The dek, word for word.
{: .post-dek }

D Month YYYY · N min read · [Label](#the-closing-section)
{: .post-meta }

</div>

<div class="post-hero-art"><img src="../assets/images/hero.svg" alt=""></div>

</div>
```

`check_site.py` checks that these match [E: 95565f66, 5cfe5daa, a79da385]:

- the front-matter `title` and the H1;
- the `description` and the dek;
- the blog index card, which repeats the title and the dek;
- the social card, whose text is recorded in `assets/social/cards.json`.

A post is wired in at five places [E: 7b8fc9d4, 35daf725, 08fb7ae1, 7125bccb]:

1. a card at the top of `docs/site/blog/index.md`;
2. a navigation entry under "Blog" in `zensical.toml`;
3. its description in the `llmstxt` sections of `zensical.toml`;
4. its social card, drawn by `python docs/scripts/social_cards.py --chrome
   /opt/pw-browsers/chromium_headless_shell-1194/chrome-linux/headless_shell` (the headless
   shell, not full Chromium, whose headless mode renders a shorter viewport and clips the
   card's foot line [E: Louis, 10 November 2026, "Error in the image"]). Open the PNG and
   look at it before committing, and revert any other card the script redrew;
5. its entry in `cards.json`, which that script writes.

**The label** in the meta line is the post's status: "Research result", "Research in
progress", "Investigation in progress", "Open question" or "Meta" [P]. It links to the
section that says where things stand. Something that will change, such as a PR's merge,
goes in one sentence on its own line in that section, not in the dek, so the cards don't
need redrawing.

### Companion posts

When a post needs prerequisites or context that would stall its story (the theory it applies, the
derivations, the reading behind it), put them in a **technical companion**: a post in its own right,
chained to the main one (Louis, 25 November 2026). The main post then tells the mibz2 effort on its
own terms and links each topic to its place in the companion.

- **Its own title and dek.** Never "Technical appendix". The title names what is inside and shows the
  tie, e.g. "Beneath the queueing network: operational laws, modification analysis and product
  form"; the dek says plainly what it covers and passes check_prose like any dek.
- **The same kind as its main post.** A kind is a post's standing; "companion" is a relation. The
  relation is marked by the card's `post-card-rel--companion` line and the hero's kicker,
  `[mibz2 · Research blog](index.md) · Companion to [Main title](main.md)`.
- **The listing:** the two cards adjacent inside `<div class="post-chain">`, main first. The
  companion's card keeps the class exactly `post-card` (the checks and release notes match it),
  names its main post with `data-companion-of="main.md"`, and ends its text with
  `<span class="post-card-rel post-card-rel--companion">Technical companion</span>`.
- **On both pages:** a `<div class="post-companion" data-role="has-companion" markdown>` in the main
  post and `data-role="companion-of"` in the companion, right after the hero. Each is one paragraph:
  a bold lead, then the link, written `[Title&nbsp;→](other.md)` so the arrow never wraps alone.
- **The nav:** a group named for the main post, holding the main post and then the companion.
- **The check:** `check_site.py`'s companion check fails a chain out of order, a
  `data-companion-of` that names the wrong card, a panel that doesn't link its partner, or either
  outside a chain.

## Reporting measurements

Each of these rules is traced to the posts, to the maintainer's edits, or to the
calibration protocol.

- **Headlines claim only `default`-state effects; name every other state in place** (Louis,
  27 November 2026). A post's title and dek may claim a speed, memory or size effect only
  for changes in state `default` in `frontier/ledger.tsv`, with the figure measured on a
  named machine. Any change in another state (`experimental`, `awaiting-review`, `prototype`
  or `target`) must be named in the sentence that reports it ("behind an experimental
  feature", "awaiting review", "a prototype", "the target"). CI's `check_prose.py` fails a
  new or edited title or dek carrying a throughput, percentage, time or memory figure unless
  the post's blog card (`frontier/blog/*.toml`) lists `changes` whose ledger rows are all
  `default`, and fails when the body's first mention of a ledgered non-default change omits
  its state word (matched by a `/pull/<N>` link, `#<N>` citation or the card's optional
  `[change_labels]` phrase, or across the body when unlinked).
- **Report every run, the unfavourable ones too.** A result rests on all the runs of the
  question, not on the best one. Report each run with its machine, since CI's CPU model
  varies by run [P: agent-team post, "neither PR run was faster there beyond noise"; E:
  a995ce87 "both bench runs, the verdict under both rules"; X: PROTOCOL §6a.7 "Keep
  negative results … No result is dropped"].
- **Give intervals, and say what they cover.** Every figure gets its point estimate and its
  95% interval, written as "−2.7% (−4.3%, −1.1%)". Then say what the interval describes
  [P: space–time post, "The intervals describe variation across the twenty rounds, on one
  machine and one corpus."; X: PROTOCOL §6, "What the interval supports"].
  - **One run's interval is within-run spread.** It understates the spread from run to
    run. Where A/A controls give that spread, add it, and give both intervals.
- **"Faster" means beyond noise.** An interval that holds zero is "no change detected",
  never "no change" and never "slightly faster" [E: 20239f0e "favourable but inconclusive;
  no detected harm, not safety"].
- **Put the prediction beside the outcome.** Give what was registered before the run (the
  prediction and the decision rule, with a link to the registration), then what came out,
  side by side. Say plainly where the outcome missed the prediction, and whether the rule
  was met [P: space–time post, "Before the run, the protocol fixed what would justify
  building a direct constructor"; constructor post, "That measurement is also formally
  invalid"].
- **Keep measured, derived and modelled figures apart,** and label each [P: the bench's
  "Modelled, not measured"; the MLP post's "comes from a static model, not a measurement";
  E: 54220de4 "marks the figures as made up"]. A model's assumptions are stated where it
  is used.
- **Count instructions as instructions, and time as time.** An instruction count is not
  a time saving [P: MLP post §4, constructor post §8].
- **Scope every result:** which machine, which corpus, which stage, how many threads, and
  what is not yet known [E: 9ea858aa "stated as not yet a decoder figure"; 6a9608e5].
- **Drop any figure you can't trace** [E: 1bd87e5a].

## The checklist

Before `publish-page`:

- [ ] The target claim is one sentence, and the dek and the description state it.
- [ ] For relayed material: all of it was read; its central idea is written in one
      sentence, and the title, takeaways and close carry it. Our own response to it (the
      experiment, its records) is at the centre, with primary sources shown and credited,
      and its instructive failures kept.
- [ ] Every figure shows a structure or mechanism, not a grouping of the prose's labels.
- [ ] The opening says what the thing is and why it matters to the decoder, then what was
      found, then how, with the route through the sections. It doesn't start in medias
      res.
- [ ] Each section answers the question the last one raised. The key step, the payoff and
      the reconnection are each stated.
- [ ] The goal questions, the held-out ones included, were answered by a fresh reader of
      the draft. Its stuck points were fixed by restructuring, and the revision was read
      again.
- [ ] Every term is defined or linked at first use, and every symbol is bound.
- [ ] The opening says why the reader should care, and the answer, before any mechanism or
      table. Section headings after it ask the reader's next question where one fits. No
      codename, item label or ID is in the prose unexplained (SPEC.OBSERVER.md, adapted).
- [ ] Every section and figure can be followed from what comes before it in the post alone:
      no "death by in medias res" anywhere, checked by the key-facts audit over every term,
      denominator, named thing and figure axis.
- [ ] The first paragraph says concretely what the title's subject is. Section 1 shows it
      working. A fresh reader asked where to start says "at the top".
- [ ] The key-facts audit is done and in the PR body. Every fact the introduction relies on
      is established in the introduction or section 1, and no question raised by the
      introduction's own figures is left open there.
- [ ] No paragraph is a précis passing as an explanation: for every procedure described,
      a reader could do one step of it on a tiny input from the text alone, or the text
      gives only the outcome and its cause and points to where the procedure is worked.
- [ ] Every process the prose describes with verbs of motion has a stepper, with a static
      summary and a no-JavaScript fallback, driven through every step without script errors.
- [ ] Where the work rests on a formal theory, the post states it formally, annotated line
      by line for its own case, with every formula checked and cited.
- [ ] The domain is explained before the routine, with a diagram for each process or
      structure and a worked example for the central idea.
- [ ] No section is dense prose where a figure would carry it. Results, comparisons,
      architectures and trade-offs each have a figure, and the key takeaways have visuals
      where they help.
- [ ] Each mechanism appears first on the toy example, worked through in full, before the
      real one. No sentence packs a cause, a consequence and a list of cases together.
- [ ] Every interactive figure has a lead-in saying what one press does, a key inside the
      figure, a narration of each step in words, a button that names its action and a step
      counter. A fresh reader, from the figure alone, could say what the next press does.
- [ ] `check_prose.py` passes the dek: one sentence, 16–28 words, at most one break and two
      figures, reading ease 35–70. It has a little joy and a flourish, and no procedure or
      caveat. The body's flagged share is reported in the PR, against a target of 15%.
- [ ] The de-slop pass is done: no mannered prose (metaphor or flourish where a literal
      phrase exists).
- [ ] No bullets carry explanation or narrative. Project jargon is defined in plain words
      or replaced.
- [ ] Public crate items link to docs.rs at the post's version. Private items and code
      lines link to GitHub, pinned.
- [ ] Every number, quotation and listing was checked against its source. Links to
      changing files are pinned.
- [ ] Every run is reported, with its machine, its point estimate and its interval. The
      prediction sits beside the outcome, and measured, derived and modelled figures are
      labelled.
- [ ] Nothing reads "your", hype, filler or process talk. There is no AI attribution and
      no byline.
- [ ] The title is plain and fits the social card. The headings say what each section
      shows.
- [ ] The figures are inline SVG with `bf-*` classes, and their captions say what the
      reader sees. Tables are right-aligned with lead-ins. Maths is in KaTeX.
- [ ] The front matter, H1, dek, index card, navigation, `llmstxt` entry, social card and
      `cards.json` match.
- [ ] Nested list items are indented by 4 spaces, and no wrapped line starts with `#`:
      write "PR #204" where a line would start "#204". `check_render.py` fails on both
      [E: 03f4d319].
- [ ] Anything that will change, such as a merge, is in one sentence in the status section.

## The evidence

The maintainer's edits, by class. The counts are of commits, and a commit can count in
more than one class.

| Class | Commits | Count |
| --- | --- | ---: |
| Figures as inline SVG, legible in both themes; animations and their controls | 145582ae 518eab5b 87e60c48 9ab002cb d0c3d46b 18f73f0f 7474ac78 33ff3ce6 765c3762 81e99bed 9367c40b 174c40f3 f017b2a2 a29d7538 db1b10c1 b7898794 3e575b12 7d40b33d 4ac1bb98 9e6b2975 c68a470f 05e26725 435a9162 cec846b6 68d735f5 1f352cb4 | 26 |
| The opening says what it is and what was found; the conclusion up front; the route laid out | e98f35dd 2464928e b69a706e 99e38b8c 41dc44fc 55a8b5c5 fabb12a6 e9cd1d08 18ec8135 6a9608e5 5cfe5daa 920b77f1 | 12 |
| Wiring: cards, index, navigation, llms.txt, card checks | 7b8fc9d4 35daf725 08fb7ae1 f19d9779 a79da385 95565f66 5cfe5daa 7125bccb b6919487 1b83630c 9fa6795e d68359a8 | 12 |
| A plainer title: no teaser, codename or emoji; it fits the card; a stable address | 443ce9ad c0e02b94 d68359a8 730f6511 8304f823 1b223368 9fa6795e 48463f89 1b83630c | 9 |
| Process detail and filler removed | 882cfd70 99e38b8c 842c0223 13e98548 54220de4 2464928e f5fd08dc 340cada7 | 8 |
| Facts corrected against the record; unverified figures dropped | bdf038fe 1bd87e5a 225f87bf 0be765db 9942497d 50e7b243 86c16c1b b52b04d7 | 8 |
| Jargon defined at first use; the thing shown before it is named | 842c0223 8304f823 340cada7 54220de4 33ff3ce6 bd734ea5 5d1794f9 18ec8135 | 8 |
| An intuition or worked example added | 54220de4 765c3762 5d1794f9 db1b10c1 5332e31b f9e74ee7 749f5483 e98f35dd | 8 |
| Links at first mention, pinned sources, credits | 54220de4 842c0223 99e38b8c 0be765db 9942497d 07c538bf db1b10c1 a7ce8ab0 | 8 |
| One line of argument: restructured, shortened, detail to an appendix | 2464928e 340cada7 f5fd08dc 98c9e8c9 54220de4 7125bccb d0640e02 | 7 |
| Misreadings closed; the example made concrete; lead-ins say what they show | 27a6b3e1 94a69d69 085c98c5 faecd907 8b7eccca da9c03d7 | 6 |
| The description says what the post finds | d6facc2a e98f35dd 6a9608e5 1d2f8cff 8304f823 54220de4 | 6 |
| Headings say what the section shows | 2e8f8757 443ce9ad 54220de4 77ed64da 96bce786 | 5 |
| Measurements reported honestly: every run, scope, "not detected" rather than "safe" | 9ea858aa 54220de4 a995ce87 20239f0e 1bd87e5a | 5 |
| "Your" changed to mibz2, we or our; the maintainer's own voice | 56d5fffc 4caf33e5 648c84e5 443ce9ad | 4 |
| Hype and overstatement toned down | 443ce9ad e98f35dd 54220de4 9ea858aa | 4 |
| Maths set as maths (KaTeX) | 882cfd70 e9cd1d08 a849ad9a a7ce8ab0 | 4 |
| A published title, dek, address or text restored | 48463f89 5cfe5daa f5fd08dc 2e449d5f | 4 |
| The rendered page looked at (`publish-page`) | 03f4d319 | 1 |

Of the 125 commits read, 119 change a post. The other six are two merges of master, two
journal-only commits (20239f0e, 96153f0e), the link-preview check (a79da385) and a CI
commit (bfaa71b2). 20239f0e and a79da385 are counted above for what they show.
