# Decisions that authorise, narrow or change policy

One entry per decision (RULES.md E2): its source, the words verbatim, the time observed, and
the rule applied. Routine work is recorded in claims, deltas and flags (`frontier/`) and, for
workstation runs, in receipts on the `evidence` branch; the retired #145 channel is a closed archive.

## 2026-11-06: the team's standing rules and MODE.md

- **Source:** Louis, in the Coordinator's session (RULES.md A4).
- **Observed:** 2026-11-06, about 13:00 UTC.
- **What was decided:** Louis relayed the response below, then confirmed it in his own words.
- **Applies:** RULES.md, all of it (A–E and S), in force from the re-pin; MODE.md M1–M3; the
  cutover in `docs/journal/2026-11-06-team-neutral.md`.

The relayed response, verbatim:

> Approve the whole RULES.md table, including the substantive adaptations and retirements.
>
> For MODE.md:
>
> - **M1:** Yes. Refer to RULES.md and STEWARDSHIP.md as the live authority.
> - **M2:** Keep "Work? Ir — not time." It is part of my intended register, not an instruction-count acceptance gate.
> - **M3:** Widen to "faster production decoder, released". Inverse BWT remains an important subgoal, not the boundary of the team's mandate.
>
> Proceed with the migration under the reviewed cutover procedure.
>
> Preserve the separation we've established: live team machinery on master, operational state on its own branches, and the Oracle's behind-the-scenes hierarchical intention record on `observatory/intention`, with independent orphan history.
>
> Keep the #220 registration unchanged. I haven't created the Oracle Work task yet, and I'll withhold the i9 results until the Oracle is configured and verified.
>
> Once the migration is complete, give me the final instruction pin to update the three existing renamed Work tasks and create the Oracle.

His confirmation, verbatim:

> (i agree with the chatgpt answer here)

## 2026-11-06: the Oracle explains; its hierarchy stays behind the explanation

- **Source:** Louis, in the Coordinator's session (RULES.md A4).
- **Observed:** 2026-11-06, about 16:45 UTC.
- **What was decided:** the Oracle's output contract changes. It writes a plain-prose account
  (`current/account.md`), answer first, for a reader who hasn't been following. Its levels stay
  as the evidence-bearing representation behind it, and the docs page shows the account first.
  Then one re-pin of the Oracle alone, and one rebuild. MODE.md, the team's authority and the
  observatory branch's architecture are unchanged.

Louis's question, verbatim:

> So I think fundamentally the problem here is that we show more of the structure of the answer than the answer itself, what you highlighted was merely a symptom of this malaise. Likewise with the jargon and internal codenames ("L0 etc"), no human explanation would ever put it that way. Likewise the content itself is not written to be intelligible to a human reader ("Louis's held i9 results"). What would you do to remedy this malaise thoroughly, fervently, durably?

The brief he relayed with it, its operative lines verbatim:

> **Please revise the Oracle's output contract and the Behind the Scenes page around the principle: the product is understanding, not the representation of understanding.**
>
> I want one coherent change to the Oracle specification and its presentation, then one Oracle-only re-pin and one rebuild. Keep MODE, the swarm's authority, and the observational branch architecture intact.
>
> The acceptance test is simple: when I open the page, I should understand what the team is doing and why before I've had occasion to think about how the Oracle represents that knowledge.

## 2026-11-06: admitting the three-team policy on workstation evidence

- **Source:** Louis, in the Coordinator's session (RULES.md A4; C6 reserves the merge
  acceptance rule to him).
- **Observed:** 2026-11-06, about 19:45 UTC.
- **The question:** CI's paired bench can't reach the changed plan (its runners have 4 cores),
  so the policy can't meet the usual rule (an end-to-end figure whose 95% interval excludes
  no change) on CI.
- **What was decided:** "Workstation A/B (Recommended)", chosen from four options (the others
  were: opt-in only; a larger CI runner; hold). The option as put to him, verbatim:

> Benefit shown on your workstation, not on CI. CI must show no regression, plus correctness tests that fake a 10-core topology. You then run one frozen same-thread-count A/B of new vs old default (run plus confirmation): ≥1.03 at 10 threads, lower bound >1, and no more than 2% slower at 11, 12, 16 and 20 threads.

- **Applies to:** this policy change only (`docs/journal/2026-11-06-three-team-policy.md`). It is
  not a general change to the merge rule.

## 2026-11-07: admitting the pipelined 3 × 3 default (0.2.6) on workstation evidence

- **Source:** Louis, in the Coordinator's session (RULES.md A4; C6 reserves the merge
  acceptance rule to him).
- **Observed:** 2026-11-07, about 09:50 UTC.
- **The question:** the three-team admission above applies to that policy only. CI's 4-core
  runners can't reach the 3 × 3 plan, so making the pipelined team with park and small the
  default at that plan needs its own admission. The evidence so far is one registered i9 run
  (`pipeline-levers/20261107T091926Z`): both levers against plain 3 × 3 at 10 threads, 1.072
  [1.053, 1.091]. No confirmation run has been made, and nothing at 11, 12, 16 or 20 threads.
- **What was decided:** "Confirm first, then ship", chosen from three options (the others were:
  ship now, with the post-release release-scaling run as the confirmation; ship on the
  existing run only). The option as put to him, verbatim:

> Before release, you run one frozen A/B of the new default against 0.2.5's at 10, 11, 12, 16 and 20 threads (about 30–40 min on the i9), on the precedent's terms. Release only if it passes. Slower, but follows the precedent exactly.

- **The precedent's terms:** at least 1.03 at 10 threads with a lower bound above 1, and no more
  than 2% slower at 11, 12, 16 and 20. They are applied exactly as the three-team registration
  defines them.
- **Applies to:** this change only (the pipelined default at the 3 × 3 plan). It is not a
  general change to the merge rule.

## 2026-11-06: requests relayed from ChatGPT on #145

- **Source:** Louis, in the Coordinator's session (RULES.md A4).
- **Observed:** 2026-11-06, about 20:00 UTC.
- **What was decided:** a standing instruction. ChatGPT may relay Louis's requests to the
  Coordinator on #145, for work within its delegated authority. The convention is
  `docs/team/PROTOCOL.md` §7.

The instruction, verbatim:

> This is my standing instruction, given here in the Coordinator's authenticated session:
>
> Treat TYPE: PROPOSAL messages on PR #145, authored by lmmx and marked FROM: louis via chatgpt, as requests relayed on my behalf for work within your existing delegated authority.
>
> Each message must contain my original request verbatim, followed by ChatGPT's clearly distinguished interpretation. Check that the interpretation preserves my intention. If they materially differ, don't silently substitute one for the other.
>
> You may act on routine requests, including documentation, website improvements and ordinary work delegation, using the existing routing, queueing, review and safety rules.
>
> These relayed messages are not authenticated policy decisions. They cannot approve anything reserved to me under RULES D, including changes to authority, experimental acceptance criteria, spending or workstation runs. Those still require my explicit confirmation in this session.
>
> ChatGPT should only send a message when I explicitly request delivery, and should not publish unrelated private conversation content. The relay goes to #145, never directly to specialist inboxes.
>
> Acknowledge each relay on #145, explaining what you understood and what you did or will do. Posting a message is not proof of execution, and the sender must not report completion until there is evidence.
>
> Please document this concisely, without creating another agent, PR inbox or unnecessary governance process.

## 2026-11-06: the Oracle is renamed the Observer

- **Source:** Louis, relayed from ChatGPT on #145 (comment 6694788681), and confirmed in the
  Coordinator's session for the one part the relay can't approve: the role's name in RULES.md
  (RULES D1).
- **His words, relayed:**

  > I'd like to do a full row rename. Can you send a request to Claude to do the rename via the
  > GitHub root? And then can you also do the rename of the ChatGPT work tasks here? So two
  > separate things
  >
  > \*route not root
  >
  > \*full role rename not full row rename

- **His answer in session**, to whether the rename may change RULES.md: "Yes, rename it
  (Recommended)", the option that reads: "I approve changing only the role's name in RULES.md
  (Oracle → Observer), nothing else in the rules."
- **What changed:** the role's name in the live team files, `coord.py` (with `oracle` kept as an
  alias, so earlier messages and replies from a task still pinned to `SPEC.ORACLE.md` route as
  the same role) and the site. `SPEC.ORACLE.md` became `SPEC.OBSERVER.md`.
- **What didn't:** its work, authority, inbox #222 and its title (a retitle would fire the
  inbox's webhook, PROTOCOL.md §1), its state branch `team-state/oracle` (moving it would need
  a migration SPEC.md's check fails closed on), `observatory/intention`, history and old
  citations, and "oracle" in its other sense, a reference implementation in the tests.
- **The Work task:** already renamed `mibz2⠶Observer⠶H` in ChatGPT. Louis re-pins its
  instructions to the merge's commit once its current assignment has its receipt.

## 2026-11-06: the Coordinator's requests to ChatGPT, and re-pins without Louis's review

- **Source:** Louis, in the Coordinator's session (RULES D: a change to how a role's
  instructions are set needs him there).
- **The question and his answers, verbatim:**
  - "How should messages from the Coordinator reach ChatGPT, so things like a re-pin don't
    need you to copy anything?" → "Check-in on #145 (Recommended)".
  - "May ChatGPT re-pin a role's Work task when the Coordinator asks, without you reviewing the
    text first?" → "Yes, with checks (Recommended)", the option that read: "Only the
    WORK-TASKS.md re-pin form, only to a commit already merged into master that contains the
    role's spec, only the named existing task, then a read-back posted on #145 that I verify
    character for character. Anything else still comes to you."
- **Before it:** he asked for messages to go back to ChatGPT as well, so he wouldn't pass them
  by hand: "i know the local i9 run requires me to read and run, but the re-pin does not".
- **A refinement from ChatGPT, adopted:** "check in with the swarm" only reads and reports;
  "process the swarm's pending requests" is the consent to carry requests out; a request
  with a REVIEW citing its ID is done and never repeated.
- **Where it is:** PROTOCOL.md §7 ("The other direction"), `CHATGPT.md` ("Requests from the
  Coordinator"), WORK-TASKS.md.

## 2026-11-06: a workstation run submitted by command counts as handed over (RULES C5)

- **Source:** Louis, relayed from ChatGPT on #145 (comment 6697379232, `FROM: louis via
  chatgpt`). He then approved the wording in the Coordinator's session (RULES A4, D1, D5).
- **Observed:** 2026-11-06, about 22:20 UTC.
- **What was decided:** RULES C5 is amended. A frozen recipe's run counts as evidence when Louis runs
  it himself and either hands its bundle over in session or runs it with the opt-in submission
  command (`just submit <recipe>`, `.just/submit.just`, `bench/submit.sh`). That command
  archives the bundle on the `evidence` branch and posts its identity and digest on #145. The
  run's identity is read from the bundle. The freeze, the provenance checks, the evidence test
  and the prohibition on timing by agents are unchanged. The command is named `submit`, not
  `publish`, on Louis's instruction: "publish" reads as publishing a package, and the Justfile
  already has `publish-rust`.
- **Applies:** RULES C5 and D5; PROTOCOL §6; CLAUDE.md, "Workstation recipes".

Louis's words in the relay, verbatim:

> in regards to what you said about auth, "automatic admission of the results as experimental
> evidence requires … amendment to C5" — i think this has probably been overly locked down,
> the thing about all these conditions on it being accepted is a bit much no? by running them
> with an automated provision to the coordinator via a PR comment in the inbox we are doing
> so… and the thing about "identifying the run" is just an implementation detail (if we need
> it identifying then we can just… put that in the comment or in the tarball itself, we
> should avoid requiring things that force us into a manual path)

The wording put to him in session, and his answer:

> A run of a registered, frozen recipe counts as evidence for its registration's question
> when Louis runs it himself and either hands its bundle over in session, or runs it with the
> opt-in publish command. Publishing archives the complete bundle immutably, on an evidence
> branch with its SHA-256, and posts its identity and digest on #145. Your running the command
> is the authorisation (A4). The run's identity is read from the bundle, not stated by you.
> This authorises no further runs, no changed method and no timing by agents.

> Approve as worded (Recommended)

And on the name, in session: "also hold up do not call it "just publish", that sounds like
publishing a package! be very careful not to tread on existing justfile naming conventions!"

Why there is no attachment: GitHub has no supported scripted way to attach a file to a comment
(`gh issue comment` has no attach option, and uploads go through the browser only). So the
bundle is a git object on the orphan `evidence` branch, linked at its commit. Pushes to that
branch start no workflow: the push triggers are master, main and `py-*` tags only.

## 2026-11-09: a breakthrough-chasing role is asked for (the Pathfinder, proposed)

- **Source:** Louis, in a Claude Code session of its own on the branch
  `claude/agent-swarm-fable-breakthrough-0u7j4d`. This is **not** the Coordinator's session, so
  whether it meets RULES A4 is for the Coordinator to record. Until then the entry is a request,
  not a decision in force.
- **Observed:** 2026-11-09, late evening UTC.
- **What was asked:** a new role for chasing step changes rather than marginal gains, built on
  the existing specs; and use of the workstation queue.
- **Applies:** RULES D8 (adding a role); PROTOCOL §9 (the queue); `docs/team/SPEC.PATHFINDER.md`
  and ROLES.md's "Pathfinder (proposed)", both written as proposed.

His words in that session, verbatim, the parts that bear on authority:

> You will find role specs in the repo for the autonomous agent swarm, including Researcher
> roles. Feel free to build on these to define a new role for this breakthrough chasing role, I
> think it is self explanatory that I am after more than just marginal gains here, I want to find
> the route to unlock seriously enhanced throughput via opportunities that have simply gone
> unnoticed and unexploited to decompress in smarter ways.

> There is an existing workstation queue mechanism you should feel free to use, as well as to
> simply present many potential avenues that you think could have outsized payoff.

And later in the same session:

> (FYI in case you didn't notice the workstation queue is primed and will take any new work you
> have to run and return the results via the repo comment relay mechanism with the tarball as an
> attachment, there are previous examples of this in the repo)

**What was done under it, and what was not:**
- the role's spec and its ROLES.md section were written, each marked proposed;
- a diagnostic recipe, `bench-phrase-knee`, was registered and frozen on that branch
  (`docs/journal/2026-11-09-phrase-structure.md`, section 6);
- **no queue entry was added and no ready tag was set.** PROTOCOL §9 gives both to the
  Coordinator, after the Researcher's PROCEED and green CI on the commit to run.

## 2026-11-10: the Pathfinder recorded as a role (RULES A4, D8)

- **Source:** Louis, in the Coordinator's session. The Coordinator asked him to confirm
  "Record Pathfinder as a role" (an inbox, `coord.py` routing, its ROLES and spec entries on
  master, a `team-state/pathfinder` branch). He replied:

  > I feel like we could potentially try to improve it and take the idea further idk, but yeah
  > we should integrate it into the swarm. Please do 1 and 2 yeah

- **Decided:** the 2026-11-09 request above is now in force.
  - **The role** is defined by `docs/team/SPEC.PATHFINDER.md` and ROLES.md's "Pathfinder".
  - **Inbox:** #314. **State:** `team-state/pathfinder`. **Routing:** `pathfinder` in
    `.github/coordination/coord.py`.
- **Unchanged:** its limits. No `src/` change, no merge, release or workstation timing of its
  own, and no self-certification. Its diagnostics go to the Researcher, and to the queue only
  through the Coordinator (PROTOCOL §9).
- **Louis's steer for its first follow-up:** take the phrase-structure idea further, and try to
  improve the copy walk (#313).

## 2026-11-10: the Pathfinder's pricing gate (RULES D: a role change, by Louis)

- **Source:** Louis, in the Coordinator's session, asking for the Pathfinder's role to be
  altered durably. In his words (verbatim, abridged only where marked):

  > What concerns me isn't the number of failed ideas. It's how far some ideas got before
  > their fundamental costs were properly understood.
  >
  > I'd want the Pathfinder to remain ambitious, but introduce a stronger filter between
  > mathematical insight and implementation. Have the Optimiser independently price the
  > complete algorithm — construction, traversal, metadata, branch prediction, memory traffic
  > and parallel coordination — before building substantial prototypes.
  >
  > There's also a danger of becoming too conservative. A transformative algorithm can
  > initially look terrible because its first implementation is terrible. We don't want to
  > kill those ideas prematurely either.
  >
  > The distinction I'd encourage is:
  >
  > Disprove the underlying advantage, not merely the first implementation.
  >
  > The best thing Pathfinder has uncovered so far might actually be the share-nothing
  > hypothesis: eliminate costly cooperation by shrinking each worker's memory footprint. That
  > gives the team a coherent architectural objective, rather than an endless collection of
  > clever BWT tricks.
  >
  > I'd be quite happy with twenty failed, inexpensive experiments leading to one 2×
  > breakthrough. I'd be considerably less happy with twenty expensive prototypes whose
  > weaknesses could have been predicted from instruction counts.

- **His examples:** the copy walk's first cost model; design E (a step against a whole loop,
  3.67× as built, #323); C and D (construction and lane bookkeeping); the parallel scanner as
  the standout (par-scan/20261110T030608Z, +61.5% on level-1 Wikidata at ten workers).
- **Decided (in force):**
  - SPEC.PATHFINDER.md gains step 3a, the Optimiser's independent pricing of the complete
    algorithm before any substantial prototype, and a whole-loop count with every design.
  - It also gains the rule "disprove the underlying advantage, not merely the first
    implementation", the preference for many cheap falsifiers, and share-nothing as the
    architectural objective.
  - SPEC.OPTIMIZER.md gains the duty to price each Pathfinder design before it is built.
  - ROLES.md is updated to match.
- **Unchanged:** the Pathfinder's limits (no `src/`, no merge, release, workstation timing or
  self-certification) and PROTOCOL §11 for negative results on a line Louis is pursuing.

## 2026-11-10: the Pathfinder's MODE stanza (by Louis)

- **Source:** Louis, in the Coordinator's session: "we need a durable pathfinder MODE. please
  provide". He supplied a stanza drafted with ChatGPT, written in MODE.RATIONALE.md's
  differential recurrence ("Smaller table? Smaller live set. Smaller live set? Independent
  workers."), to be placed after the Optimiser's stanza, with SPEC.PATHFINDER.md switched from
  the Researcher stanza to its own.
- **Decided (in force):**
  - MODE.md gains the Pathfinder stanza verbatim, after the Optimiser's, and its history line
    records the amendment.
  - SPEC.PATHFINDER.md now says "Follow MODE.md's Pathfinder stanza".
- **Unchanged:** the spec's operational rules (#327) and the register of the other stanzas.
  MODE.md is changed only by Louis.

## 2026-11-10: Codex implementation delegate and Coordinator continuity (owner request; setup PR proposed)

- **Source:** Louis, directly to ChatGPT after Claude's weekly quota interruption. His words:
  > sure, do it!
  >
  > yes set it all up, we do not want the coordinator to be a single point of failure
- **Proposed in a separate setup PR; not active until merged:** the new `codex` implementation delegate uses issue #363, `team-state/codex` and `coord.py` routing; actual Codex sessions remain manually launched. The existing Coordinator may be operated by an expressly owner-activated ChatGPT Work session during a Claude outage, with a visible `ACTOR:` attribution, no concurrent operator, and a return-of-control LOG. See `docs/team/CODEX-PILOT.md` and `docs/team/COORDINATOR-FAILOVER.md`.
- **Not authorised by this decision:** new mathematical authority, self-review of unsafe Rust, relaxed B5 or evidence gates, autonomous workstation runs, automatic paid compute, bypassed merge checks or silent default flips.
- **Activation check:** the change takes effect only when this setup PR has merged into master; an actual Work task and Codex run must be started and acknowledged separately. No automatic event-trigger has been installed by this PR.


## 2026-11-26: scoped branch protection

- **Source:** repository owner, directly in the ChatGPT conversation, authorising recording in the frontier rather than relaying messages to agents.
- **Observed:** 2026-11-26 UTC (exact message timestamp not available).
- **Owner's words, verbatim:** "Send" (in response to the proposed two decisions and offer to record them).
- **Applies:** RULES A4/D, `frontier/claims/branch-protection.toml`.
- **Decision:** approve mechanical safeguards on master without introducing mandatory human reviews or obstructing autonomous integration. The detailed approved scope and limitations are recorded in `frontier/deltas/2026-11-26-owner-decisions.md`. Implementation remains subject to the existing striated merge and review rules.

## 2026-11-26: three-arm experiment deferred

- **Source:** same direct owner conversation and confirmation as the preceding entry.
- **Observed:** 2026-11-26 UTC.
- **Owner's words, verbatim:** "Send" (confirming the two decisions offered for recording).
- **Applies:** RULES D, C2; `frontier/claims/three-arm-experiment.toml`.
- **Decision:** defer expenditure until the frontier has stabilised and the design has been refined; no new token or workstation expenditure is authorised. Fresh approval is required for a revised, bounded pilot. See `frontier/deltas/2026-11-26-owner-decisions.md`.

## 2026-11-26: autonomous blog publication

- **Source:** repository owner, directly in conversation following the merge of #959.
- **Observed:** 2026-11-26 UTC.
- **Owner's words, verbatim:**
  > i think a standing rule that we should just get new blog merges out and not wait to approve is worth having, it’s just a blog, the ‘deploy’ is not something worth gating at all. it is pathological to introduce some manual step, if it needs modifying we will just do a further pass
- **Applies:** ordinary blog-only PRs and the frontier's blog board; standing publishing authority.
- **Decision:** publish without waiting for owner or independent editorial approval or for deployment/preview/visual polish; merge on the existing minimum mechanical publication checks and make corrections as follow-up PRs. No change to production, protected-rule, release, experimental or spending gates. See `frontier/deltas/2026-11-26-blog-publishing-authority.md`.

## 2026-11-26: conversational participation in the frontier

- **Source:** repository owner, directly in conversation about the frontier and its first blog post.
- **Owner's words, excerpt:** “if we're having a chat and you think that, you know, the implicature of the conversation is to go and provide some, you know, substantive change to the repo, that's the entire point, isn't it?”
- **Decision:** Conversation about this repository can itself imply permission for a concrete, relevant contribution within the participant's existing authority. Do not require a lexicon incantation or ask the maintainer to relay observations when an appropriate edit, delta, or claim is available. Humans and agents participate in the same shared state. Explicit read-only requests, genuine ambiguity, existing holds, protected-path gates, scope and expenditure boundaries, and RULES D reservations remain unchanged.
- **Implementation:** the entry to the frontier loop, not a new role or autonomous background process. Record a substantive contribution when warranted; don't manufacture one for every question.

## 2026-11-26: remove routine approval and irrelevant CI

- **Source:** direct owner conversation. Owner's words: “no you dont get me: i mean that we are basically adding bureaucracy, i am not trying to just accept it and play its game! first the CI runs of rust tests for a markdown edit, and now these arbitrary ‘another agent must review’. how can we fix these?”
- **Implementation of that direction (prospective until integrated):** author integrates ordinary work on applicable mechanical, correctness, parity and frozen performance gates, regardless of path; retain independent scrutiny only for substantive safety/authority/experimental-gate changes, B5/C6 and actual material objections. Protected paths remain visible and RULES D remains binding. Already-authorised config changes are mechanical. Route heavy CI from actual changed inputs; pin the induction prose fixture. No new spending, cap change, or retroactive gate relaxation. This prospective policy becomes operative on integration of this PR under the preceding rules, not by this record alone.

## 2026-11-27: resolve redundant escalation of the autonomous integration rule

- **Source:** direct owner conversation following the report of the new blocked decision proposed in #1010. The owner was told the exact substance of #995 (author-owned ordinary integration, relevant CI, retained substantive safety review) and that the new request repeats his earlier instruction to remove arbitrary peer review. His response: “if claude’s request is ill founded then take control of that, do not force me to consider nonsense”.
- **Disposition:** the original explicit direction to remove arbitrary routine peer review, not merely expedite it, supplies the owner policy direction; the latest instruction delegates resolving this redundant escalation. Do not require a second owner choice merely because the implementation was described as prospective. Treat #995 as the implementation of that direction, not as an already operative rule. Retain independent integration of this transition under the old policy, and all substantive safety, authority, B5/C6, evidence, material-objection, spending and applicable mechanical gates. If independent review identifies a genuinely distinct reserved decision beyond this scope, record that specific issue; do not manufacture a general approval ballot. No new spending or widening beyond the stated change.
- **Related work:** #979 implements non-conversational swarm execution; reconcile its instruction changes without weakening either policy. #1010's unrelated MTF fold work is not dependent on a fresh owner decision on #995.

## 2026-11-29: narrow the synthetic-random trade-off in performance policy

- **Source:** direct owner conversation, following the #1567 benchmark and its original STOP verdict. Owner's words: “hmm can we perhaps change how we take these results into account? i vote to change the rules in favour of this one, the smallest rule change that will favour wikidata and text over random (and im not sure what records is, should i be concerned about that?)”
- **Evidence:** #1567's paired CI bench (46259897573, head `df6c129a` vs `7ee1731`): text −5.9%/−3.7% at 1/2 threads, Wikidata −1.8% at 1 thread, random +2.6%/+5.1%/+3.9% at 1/2/4 threads. At 2 threads text improves beyond noise. `records` is synthetic 4-byte integer data (`tests/common/mod.rs::corpora`), not real JSON/record dumps; retain its existing guard. The measured RSS changes are within the general policy's 10% allowance, but the registered 0.5% guard was missed.
- **Implementation of owner direction:** in PERFORMANCE-POLICY §2 rule 3, permit `random` above 5% and up to 6% only with a statistically supported primary wall-time gain at the same thread count and no primary loss beyond noise anywhere. The selected ceiling is the smallest practical whole-percentage extension; it is chosen with data known, not a pre-data claim. All other limits and corpora remain. Apply prospectively when integrated. Preserve the original registration, measured results, STOP verdict and dead-end row (B4/C2). The preserved RLE1 implementation can be separately assessed against current master under the revised ordinary production policy, with one paired acceptance run on that new head and all correctness, independent B5 review, exact-head CI and release stabilisation gates. Do not re-run the old frozen experiment or require a placebo explanation as a separate precondition for a passing production candidate. Defer the still-unperformed discriminator as an independent idea with its original frozen diagnostic rule intact; replace its open slot with the new production admission, not two concurrent implementations. No additional workstation spending or gate waiver.

## 2026-11-30: scoped owner approval of bounded-slab forward-anchor-lanes

- **Source:** Owner, in the ChatGPT conversation, answering the explicitly described pending `forward-emission-promote-decision`.
- **Observed:** 2026-11-30, 09:41 UTC (recording checkpoint; no GitHub comment ID for this conversation).
- **Owner's words, verbatim:** “oh, permit that blocked decision”
- **Applies:** RULES D / C2, existing Option 1 in the claim. Directly authorise the tested bounded-slab mechanism as a default-path candidate on the strength of evidence `22f2d7d6`, accepting that particular recorded RSS miss. The original pre-data rule and its DO NOT ADOPT verdict stand unchanged. The independent readback's order-dependent RSS uncertainty stands. This authorises no different implementation, general RSS threshold change, bypass of safety or CI, or exemption from the ordinary current-pin release gates. Rebase and acquire normally. See `frontier/deltas/2026-11-30-forward-emission-owner-approval.md`.

## 2026-11-30: recover orphaned PR #1743 and build the general orphaned-PR path

- **Source:** direct owner message to the pulse custodian session, 30 November 2026, about 10:10 UTC.
- **Owner's words, verbatim:** “Authorise recovery of orphaned PR #1743 by an independent participant, since its producer has departed and released its hold. Preserve all substantive review and CI gates. Implement the general orphaned-PR recovery mechanism so this obstruction cannot recur. Integrate the already-authorised forward-lanes promotion decision #1747 too. Continue the pulse normally.”
- **Applies:** a participant other than #1743's producer may take over #1743 (rebase onto master, set the head card to `review` with `pr = 1743`, integrate) without the producer's handoff declaration, under every ordinary gate. `orphaned-pr-handoff` is admitted at P1 with its frozen stop test unchanged; it generalises the path (released or expired producer hold only; a live hold still refuses). No gate is waived and no other PR's ownership changes. #1747 was integrated by the custodian at `828f165`. See `frontier/deltas/2026-11-30-orphaned-pr-recovery-owner-authorisation.md`.

## 2026-11-30: a harness-appended PR-body footer is acceptable

- **Source:** direct owner message to the pulse custodian session, 30 November 2026, about 11:05 UTC, after the auto-mode permission classifier twice refused to open a PR for branch `explore-walk-cliff-clock` (incident `2026-11-30T094641Z-72e95b`). Louis's reading, from asking the refused session: the standing "no footer in PR bodies" wording contradicted the harness's automatic footer, so the classifier saw opening the PR as breaking a standing instruction.
- **Owner's direction (paraphrased from the spoken message):** ideally no footer, but if the harness will add one automatically, that is acceptable, because an automated workflow strips it in accordance with the repository's house style.
- **Applies:** CLAUDE.md "No AI attribution" (PR bodies), and the identity lines of AGENTS.md and GEMINI.md. Commits, squash messages, PR titles, author and committer identity are unchanged: still no AI attribution. The `no AI attribution` workflow's stripping and checking are unchanged.

## 2026-11-30: concurrent independent pulses

- **Source:** direct owner conversation, after the owner reported launching a pulse in both Antigravity and Claude Code and was told the repository admitted only one recruiting run. Owner's words: “Oh crap... We need to allow multiple pulses!”
- **Applies:** allow separately authorised pulses to overlap, each with its own custody, generation and charged-attempt ledger and fixed cutoff/deadline. Implement an atomic shared registry with a configurable concurrent-pulse admission cap, initially two to match the two requested harnesses; preserve the legacy active pulse's identity and bounds. No concurrent asynchronous flux, automatic successor, enlarged per-run budget, or waiver of quiet, holds, admission, review, exact-pin workstation evidence or independent custody. Each generation waits for its own custodian's work, not the completion of another registered pulse. Keep real unknowns and unfinished finite swarms as blockers. Antigravity may use the existing independent own-clone retirement procedure for a pulse only after verifying it can sustain custody and bounded wakeups through the pulse. The owner did not specify a numeric concurrent-run limit; two is the initial implementation choice, not a permanent harness ceiling. Prospective after review/merge.

## 2026-11-30: release the stranded `orphaned-pr-handoff` hold

- **Source:** direct owner message to the pulse custodian session, 30 November 2026, about 14:57 UTC: “Can the orphaned PR recovery hold just be taken off that one please? I didn't anticipate this kind of failure mode and want to fix it structurally.”
- **Why it was stranded:** antigravity peer 13 (swarm `8f9f00`) held `hold/orphaned-pr-handoff` in integration phase for PR #1758. Its checkout was deleted mid-test, destroying `.git/frontier-instance`, so no checkout could pass `verify` or `release` (incident `2026-11-30T110900Z-e4b91d`). The lease would have reserved `frontier/tools/frontier.py` and its tests until 18:46 UTC, blocking #1758's integration and the P1 `release-tag-shallow-clone` fix.
- **How:** `frontier.py` has no release path for a lease whose instance is lost, so the custodian wrote the release directly: one commit on `hold/orphaned-pr-handoff` setting `released = true`, pushed with `--force-with-lease` on the exact tip `930b86d4` (new tip `8aaa8a0e`). PR #1758 is untouched and open for ordinary independent integration.
- **Follow-up:** the owner intends a structural fix so a lost instance cannot strand work for hours; until then, a stranded hold needs this owner direction.

## 2026-11-30: double swarm population and recruitment limits

- **Source:** direct owner message in the ChatGPT conversation.
- **Owner's words, verbatim:** “I wanna increase the limit so i can run a bigger swarm. Double the size of the limits”
- **Decision:** double the configured population and recruitment-count limits: ordinary swarm target 20 to 40, live holds 20 to 40, flux live and cumulative launches 20 to 40 each, flux rate ceiling 4 to 8, pulse wave 9 to 18 and configured pulse attempts 45 to 90.
- **Scope:** the known Claude harness ceiling remains 49 (effective pulse attempts cannot exceed it). Run durations, generation count, check cadence, quiet/drain behaviour, research admission limits, existing run bounds and all substantive gates remain unchanged. No launch is authorised by this configuration edit alone.

## 2026-11-30: harness-independent terminal custody for finite swarms

- **Source:** direct owner conversation following the Codex cloud peer-retirement obstruction (#1780, incident `2026-11-30T114003Z-ed44c9`). Owner's words: “i don't ever want to require myself to participate fo make these operate correctly.” After the successful concurrent admission report, the owner requested: “Okay, so can you now go in and make that fixed durable please? If you've not already done so. I don't think you have”.
- **Evidence:** run `20261130T113450Z-d95285` started one peer; run `20261130T114605Z-79bda2` records five more launched while the first was still working after the owner clarified the finite retirement procedure. The runtime reported six slots, independently isolated clones, GitHub access and an acquired hold. As of the last records at 11:47 UTC, all six had started, no native archives or confirmed terminal retirements had been recorded. The archive tool was absent and the internal state service unavailable; do not use that private service as a substitute.
- **Applies:** SWARM.md and the linked entry instructions. A bare `swarm` (also `swarm()`) means execution without another prompt. Within the existing authorised finite batch, use the actual runtime headroom, qualify the first peer's capabilities without serialising the wave on its completion, and use verified terminal retirement where native archive is unavailable and the actual lifecycle supports it. Require independently observed completion, durable exact handoff, preserved checkout, released/transferred holds and no reactivation; native flags remain binding. Report actual archives, verified terminal retirements and outstanding custody separately. Preserve one original run's deadline and limit; no refill, spending increase, flux/pulse change, assignment, unsafe termination or weakened preflight. The rule is conditional on verified runtime properties, not an assertion that every hosted runtime supports the procedure. No further owner prompt is required for this already-authorised procedure.

## 2026-11-30: verified terminal retirement for an explicitly requested pulse

The owner extended the finite custody provisions of #1784 to Codex pulse when native archival is unavailable and native recruitment capacity demonstrably returns. Each charged attempt binds a unique handle and independent clone. A terminal turn, preserved checkout, published disposition and transferred or released ownership must be independently verified. Record the terminal receipt separately from native archival. Subsequent generations require fresh capacity above the previous occupied-slot observation. The run-local barrier from #1808 and the original shared workstation, reservations, deadlines, generation and spending limits still apply.

## 2026-12-01: bounded bootstrap recovery, distinct from a regulatory swarm

- **Source:** direct owner conversation after the pulse recovery admission was blocked on an independent reviewer. The owner asked how to make regulatory recovery actionable without another owner intervention, distinct from a regulatory swarm; after the proposed bounded recovery allowance, the owner's words were: “ok set that up. don’t stop at establishing a PR, i want to merge the PR so it becomes real.”
- **Decision:** adopt the bounded bootstrap recovery principle in `frontier/SWARM.md#bootstrap-recovery`: prefer existing participants and actual remedies; admit a peer under the narrowly scoped standing allowance only with verified capacity, safe independent custody and the reviewed enforcement path. The chosen initial conservative operational limits are one outstanding recovery peer repository-wide, two charged attempts per obstructed authorised operation, a fixed two-hour episode including a final 30-minute drain reserve, no automatic rearming or recursion. Existing owner authorisation for individual recovery of the November 30 stranded pulse remains separate.
- **Authority:** RULES A4/D and ordinary independent scrutiny for changes to safety/authority enforcement. No new launch merely by merging this decision, no extra capacity or new spending beyond the bounded allowance, no changed original run deadlines, no new role, no override of quiet/drain or other safety, preservation or integration gates. The implementation claim freezes the required checks before activation.

## 2026-12-01: bidirectional research-intent pressure

- **Source and decision:** direct owner conversation; [full decision and evidence-linked specification](2026-12-01-research-intent-feedback.md). Methodological exposition should also sense divergence between research purpose, proxies and evidence, attracting justified reformulation rather than easier unrelated work. The permutation atlas is the first application, not an allowlist. Preserve scoped STOPs and the lower-wall-time purpose; distinguish product-value from construction obstructions. General sensor proposed for independent review; no new launch, spend, adoption, publication or authority override.

## 2026-12-01: sensed performance trade-off pressure and Segmented scratch rescue

- **Source:** direct owner conversation after reviewing the physical i9 result for #1819/#1872 (36 of 37 gates passed; only pattern/1 wall failed).
- **Owner's words (excerpts):** “Wikidata is our primary. But then text is probably our secondary”; “I don't want to make an exception in this like, you know, one-off defect fix way”; “more like of a soft approach to interpret, how we interpret it”; “There's a process failure here. But yeah, I do want to rescue that one in particular because I think it's fallen afoul of this process failure”.
- **Decision:** establish the general sensed trade-off assessment in PERFORMANCE-POLICY §2a: distinguish the frozen experimental verdict from a later production decision, favour evidenced utility on important workloads, and expose worthwhile mechanisms stranded by disproportionate performance-only vetoes. No count-based override or invented numeric corpus weights. Existing hard protections and frozen results remain binding. The precise ranking beyond Wikidata/text and new general numerical limits are not set by this instruction.
- **Specific application:** the owner requests a separate rescue of the Segmented scratch flat arena/reserve-cap mechanism and an exception for its isolated observed pattern/1 wall trade-off (+12.25%). Preserve #1819's STOP; evaluate a current candidate under the separate production-admission path with independent review, current applicable evidence and all remaining guards. The distinct decoupled-flush route remains an option, not a mandatory extra research cycle.
- **Applies:** RULES D/C2/C6; independent review of this policy change and mechanical enforcement; log the prospective policy decision on #145. No new spend, launch, forced hold release or immediate adoption.

## 2026-12-02: coordinator removal completed; RULES migrated by meaning; #145 retired

- **Source:** Louis, in his own Claude Code session on 2 December 2026, giving the task he tracked as issue #2393 (the quotes are from that session's instruction, not the issue body).
- **Owner's words (excerpts):** “We abolished the coordinator in favour of autonomous, participant-owned coordination, but I have discovered that the migration is incomplete. PR #145 remains an active message board with obsolete role addressing, instructions and terminology.” “Audit the repository against the intended coordinator-free architecture, including the published blog, RULES, frontier machinery, harness instructions, operational documentation, workstation scripts and workflows. Complete the migration by meaning, not just by replacing terminology.” “Eliminate coordinator-directed communication and general-purpose central message boards.” “Preserve workstation observability through durable, discoverable start, completion, failure and evidence receipts, including exact pins, ETAs and overrun detection.” “Reconcile with existing migration work, including #1065.” “Rename and retire #145 appropriately, ensuring no in-flight workstation evidence is lost.” “Do not make me an approval dependency for routine implementation decisions.”
- **Decision (RULES D1):** #1065's migration of RULES.md off the coordinator is adopted, with the independent review's recommendations (`frontier/deltas/2026-11-27-migrate-rules-review.md`) applied: drifts 1–5 reverted to the original meaning; for drift 6 the review's own recommendation is taken (the owner delegated routine implementation decisions: "Do not make me an approval dependency for routine implementation decisions"): a B5 objection is resolved by its reviewer, and by a different agent from the implementer only when the reviewer's session is gone. OWNERSHIP.md, PERFORMANCE-POLICY.md, STEWARDSHIP.md and RELEASING.md read the former Coordinator's operative duties as the acting or integrating participant's, under the same gates; owner-reserved decisions stay reserved. Workstation start, end and evidence notices become durable receipts on the `evidence` branch; #145 is renamed and closed as a read-only archive.
- **Applies:** RULES A4/D1; prospective only. Recorded verdicts stand (B4, C2); no gate is relaxed, no authority widened, no spending or role added.

## 2026-12-03: cooperative experimental lifecycle migration

- **Source:** Louis, in his own Claude Code session on 3 December 2026, after the five assessments in `docs/journal/2026-12-03-cooperative-queue-frontier-integration.md`.
- **Owner's words (excerpts):** “Implement the cooperative physical R&D lifecycle migration … This is an explicit, bounded engineering intervention before ordinary autonomous swarms resume. Proceed to implementation, not another general audit or proposal.” “Use the existing runner, receipts, continuation and frontier mechanisms. Do not introduce a parallel orchestration system.” “Register four coherent implementation work packages through the existing frontier, with disjoint owned paths, explicit shared interfaces and regression acceptance criteria.” “Respect the existing admission ceiling and actual reservations.” “execute one bounded pref swarm 4 with a common preference for this migration … Do not assign individual agents, duplicate owned surfaces, increase admission limits, refill the swarm or launch successors.” “Do not confuse hermetic tests, merged code, queued experiments or partial evidence with a successful live demonstration.” “finish cleanly without establishing a permanent migration role or additional administrative process.”
- **Decision (RULES D2/D6 scope):** the owner authorises implementing the cooperative lifecycle across the frontier tools, bench runner/receipts and workflows named in `bench/cooperative/LIFECYCLE.md`, through ordinary claims, holds and exact-head integration. No new infrastructure, role, spend or relaxed gate; release preflight and recalibration stay atomic; frozen verdicts stand. The physical demonstration uses ordinary frozen/green registration and standing workstation authority.
- **Applies:** RULES A4/D; prospective only.

## 2026-12-04: physical experimentation does not wait for Podman housing

- **Source:** Louis, in his own Claude Code session on 4 December 2026, with a `preference swarm 6` instruction.
- **Owner's words:** “Podman deployment is not a prerequisite for immediate physical experimentation. Continue using the existing deployed native cooperative workstation runner while Podman housing is being developed. This supersedes the temporary post-Podman restriction in today's investigation records, without removing other safety, review or experimental validity gates.”
- **Decision (RULES D scope):** bounded schema-2 cooperative experiments may be prepared, registered, readied and queued on the existing native cooperative runner now, under ordinary standing workstation authority. The “after Podman housing (#2482)” deferrals written in the 4 December deltas no longer block physical transfer; those deltas stay append-only and their other conditions (exact pins, full-output correctness, equal total-thread budgets, A/A validity controls, workload guards, RSS accounting, finite budgets, B5 for new unsafe code, independent review where required) still apply. `workstation-podman-housing` continues as ordinary engineering; its deployment is not a gate on experiments. No new scheduling infrastructure, spend ceiling, governance change or production adoption is implied.
- **Applies:** prospective, from 4 December 2026.

## 2026-12-13: the journal's bibliography, kept current by the site build

- **Source:** Louis, in his own Claude session on 13 December 2026 at 11:00 UTC.
- **Owner's words:** “claude can you mine the mibz2 journals for all their references and identify the full bibliography for the journal? i think we should keep that as a going concern”
- **Decision (RULES D scope):** a generated bibliography of `docs/journal/` (`docs/scripts/bibliography.py`, curated metadata in `docs/journal/bibliography.toml`, the page `background/bibliography.md`), regenerated by the existing site workflow on every build. The workflow gains two script steps and a path filter; no new infrastructure, gate, role or spend. Nothing refuses a journal entry: new references reach the page at the next build, and uncurated ones are listed rather than blocked.
- **Applies:** RULES A4/D; prospective. Claim `journal-bibliography`.

## 2026-12-13: one-off exact-tip release of the stranded sensed-remedy integration lease

- **Source:** Louis, in his own Claude Code session on 13 December 2026, answering the `needs_louis` request recorded by #3244.
- **Owner's words:** “I authorise the recommended one-off exact-tip owner release of the stranded hold/sensed-remedy-single-acquisition reservation, as requested in #3244. Verify preservation, terminal integration and unchanged lease identity before release. Record the evidence, verify the release on origin and complete the outstanding custody obligations.”
- **Decision:** release only `hold/sensed-remedy-single-acquisition` at its exact tip `5bbd847094cbf87d8cbd811119703c229635d033`, as the 2 December precedent did. Evidence and readback: `frontier/deltas/2026-12-13-sensed-remedy-owner-release.md`. It is not prospective authority to rewrite holds; the lesson (merge, never rebase, after `take-review`) stands.
- **Applies:** this one reservation; RULES D. No gate relaxed, no other lease, PR, branch or run changed.

## 2026-12-13: release completion as one campaign; #2713 recovery authorised, gates not waived

- **Source:** Louis, in his own Claude Code session on 13 December 2026, with a `pref swarm 3` instruction, answering the `needs_louis` on `release-0-5-24-a6a`.
- **Owner's words:** “Resolve the outstanding crate packaging defect immediately. #2713 was tested but closed unmerged. I authorise recovering and integrating that correction against current master, verifying the actual packaged contents, size and buildability. Resolve the incomplete 0.5.24 publication through the appropriate release procedure.” Also: “Complete and activate the existing release swarm mechanism (#3223, release-swarm-scope), including its remaining wiring, independent scrutiny and operational verification”; “Progress OutScratchFlat towards production adoption and release, following the successful physical source-port replication in #3246. Prioritise the shortest legitimate production-validation path against the shipped decoder over further speculative variants.” And: “Packaging recovery has immediate priority and must not wait for OSF adoption … Preserve all scientific, correctness, independent-review, ownership and publication safeguards. Do not waive performance gates.”
- **Decision:** #2713's closure is not to stand: its packaging exclude may be recovered onto current `master` and integrated under ordinary checks, with the packaged file list, `.crate` size and a build from the packaged crate verified. The `needs_louis` request for a §3.5 exception is answered by “do not waive performance gates”: no exception is granted, so the unpublished crate is completed by the ordinary gated release procedure (RELEASING §4.3 follow-up release with whatever recalibration and preflight the gate demands), not by an off-procedure tag. The packaging fix does not wait for that gate. #3223 and OutScratchFlat production validation proceed under their existing review and PERFORMANCE-POLICY gates.
- **Applies:** this release campaign; RULES D. No gate relaxed; no refill or successor swarm.

## 2026-12-13: whole-output first-touch (0a276e1a) goes to production validation under §2a/§2b

- **Source:** Louis, in his own Claude Code session on 13 December 2026, during preference swarm run 20261213T192207Z-393fc0, on the r1 readback in #3255.
- **Owner's words:** “The whole-output first-touch result in #3255 is a highly desirable performance trade-off. An 18.2% wall-time reduction for 2.85% more CPU time is absolutely worth pursuing for production. Apply my existing PERFORMANCE-POLICY §2a and §2b direction. Preserve the original frozen experimental verdict, but do not allow the auxiliary 2% CPU target to veto production admission. Preserve the exact candidate at 0a276e1a and pursue its shortest legitimate production-validation and adoption path, alongside OutScratchFlat, within the existing release-completion campaign. Also verify why the existing performance-tradeoff-pressure mechanism did not bring this opportunity forward automatically, if it has not already done so. Retain all standing correctness, memory safety, primary wall-time, secondary workload, independent-review and release safeguards.”
- **Decision:** the r1 short-of-PASS verdict (CPU 1.0285 against the locally registered 1.02 bound at Wikidata 10T), the dead-ends row and #3247's closure stand as recorded (C2). The 1.02 CPU bound is an auxiliary target under §2b and does not veto production admission. The exact candidate is `0a276e1a2ae1f0aa5fe681b0208c5b857f87f5e1` (origin `claude/whole-output-prefault-r1`), to be advanced by the shortest ordinary §1–2 production-validation and C6 adoption route, with independent review, standing primary/secondary/memory guards and the release gates unchanged; it is release-completion work alongside OutScratchFlat. Separately, why `performance-tradeoff-pressure` did not sense this opportunity is to be established and repaired if it is a defect.
- **Applies:** this candidate and that diagnosis; RULES D. No gate relaxed beyond §2b's existing direction; no frozen verdict altered; no new spend authority.

## 2026-12-13: aggregate CPU time is a cost to weigh, not a production veto (PERFORMANCE-POLICY §2d)

- **Source:** Louis, in his own Claude Code session on 13 December 2026, during preference swarm run 20261213T192207Z-393fc0.
- **Owner's words:** “Amend PERFORMANCE-POLICY prospectively to clarify that an increase in aggregate CPU time beyond an experimental target, such as 2%, is acceptable where it is outweighed by a disproportionate, statistically established gain in elapsed-time performance and decoding throughput. CPU expenditure is a cost to be weighed, not an absolute production veto. Assess the magnitude of the throughput benefit, additional CPU cost, memory consumption and effects across workloads. The whole-output first-touch result in #3255 is a motivating example: 22.2% greater throughput for 2.85% additional CPU time is an attractive trade-off. Preserve existing frozen experimental verdicts, but allow separate production admission under this policy. Retain all standing correctness, memory safety, primary wall-time and secondary workload safeguards. Record this owner direction and independently review the policy amendment.”
- **Decision:** new PERFORMANCE-POLICY §2d. A CPU-time increase beyond a locally registered target does not veto production admission where a statistically established primary elapsed-time gain clearly outweighs it; the integrating author weighs throughput gain, CPU cost, peak RSS and every other cell, and records the weighing. No fixed exchange rate and no new numerical CPU limit. §1, §2 rules 1–4, §2c and the release gates are unchanged; frozen verdicts stand (C2).
- **Applies:** prospectively from 13 December 2026; a change to the standing acceptance rule, so reviewed by a different agent before merge (RULES C6, O2).

## 2026-12-13: §2d clarification — §2 rules 1–2 unchanged; neutral cells acceptable

- **Source:** Louis, in his own Claude Code session on 13 December 2026, after reviewing the merged PERFORMANCE-POLICY §2d (#3258).
- **Owner's words:** “I’ve reviewed the merged §2d and approve its intended principle, but please correct one ambiguity. The wording requiring the 95% interval to exclude parity on each primary corpus and thread count could inadvertently impose an all-cells improvement requirement. Explicitly retain §2 rules 1–2: at least one statistically established primary wall-time gain, with no statistically established primary wall-time loss elsewhere. Neutral cells are acceptable. CPU increases in neutral cells should inform the overall trade-off assessment, not constitute a new automatic veto. Make this a narrowly scoped clarification, preserving the remainder of §2d.”
- **Decision:** §2d's assessment bullet now restates §2 rules 1–2 (one primary gain beyond noise, no primary loss beyond noise, neutral cells acceptable) in place of a per-cell parity-exclusion requirement. CPU increases in neutral cells and elsewhere are weighed in the overall assessment, not an automatic veto. The rest of §2d is unchanged.
- **Applies:** prospectively from 13 December 2026, as §2d.

## 2026-12-13: 0.5.25 scope — OutScratchFlat in production with the packaging repair, subject to adoption

- **Source:** Louis, in his own Claude Code session on 13 December 2026, during preference swarm run 20261213T192207Z-393fc0.
- **Owner's words:** “Clarification of my intended release scope: I want 0.5.25 to include OutScratchFlat enabled in production, subject to successful adoption validation, alongside the crate packaging repair. Reconcile the current release candidate and workstation queue accordingly. Preserve the value of any physical evidence already obtained, avoid unnecessary repetition, and determine the shortest valid route to a combined release. Do not interrupt an executing experiment or waive adoption and release safeguards. Report which release checks need to be superseded once OSF is adopted.”
- **Decision:** 0.5.25's intended content is the packaging repair (#3252) plus OSF in the default decoder (#3253), if and only if OSF's frozen C6 i9 adoption confirmation (ADOPTION.md) and its CI paired bench pass. #3253's own condition "not before the 0.5.25 Deploy Release" is superseded by this scope: on a passing adoption it merges before the release, and the merged master becomes the new 0.5.25 candidate. That candidate then needs the §3.1/§3.2 CI checks, a §5c recalibration and a §3.5 preflight of its own, since OSF changes worker cost (RELEASING §3.4, §5c). The pin at 628eb52d, its recalibration and its preflight are explicitly superseded for the combined candidate, but kept as evidence. If OSF does not adopt, that pin remains the packaging-only 0.5.25 under its own gates. No gate is waived and no running job is interrupted.
- **Applies:** release-0-5-24-a6a and decoder-composition--osf-production-port; RULES D.

## 2026-12-13: 0.5.25 is measured against 0.5.24; bounded secondary trade-offs go to the owner

- **Source:** Louis, in his own Claude Code session on 13 December 2026 (release holder's session, preference swarm run 20261213T192207Z-393fc0).
- **Owner's words:** “1. The latest successfully published Python version is 0.5.24, at py-0.5.24 (a62c6de6). The crates.io failure does not mean 0.5.24 never shipped. The combined release must establish its incremental performance against 0.5.24, not merely 0.5.23. Preserve the existing mandatory crate gate and reconcile the baseline-selection discrepancy between release_preflight.py and release_scaling.py without unnecessary duplicated experiments. 2. Pattern and random are secondary workloads. Moderate regressions on these are substantially less important to me than established improvements on Wikidata and text, particularly on the target workstation. I do not want the same-thread numerical trade-off rule to cause disproportionate rejection of useful improvements. Report the binding exact-head benchmark result first. If the only impediment is a bounded secondary regression, bring the specific trade-off to me for disposition. Preserve frozen experimental verdicts, primary regression safeguards, correctness and memory requirements. Do not rerun merely to obtain a favourable result.”
- **Decision:**
  1. The §3.5 gate's previous release is the last published release, crate or Python: `release_preflight.py` uses `release_scaling.py`'s v/py inventory rule (#3271), which resolves `py-0.5.24` (`a62c6de6`). 0.5.25's preflight runs once against it. The 0.5.23 → 0.5.24 leg is already evidenced, because 0.5.24's decoder is `fad4dc5a`, so nothing is duplicated. The crate gate stays mandatory.
  2. When a candidate's only obstacle is a bounded secondary loss under PERFORMANCE-POLICY §2 rule 3 (pattern, random and the other secondaries), the integrating author does not reject it by rule. They bring the specific trade-off (cells, intervals, primary gains with the machine named) to the owner for disposition. Primary-loss safeguards, correctness, memory, frozen verdicts and "one bench run decides" are unchanged. The §2 text itself is not amended here.
- **Applies:** prospectively from 13 December 2026; RULES D. First application: #3253's binding CI bench at `35f1bc7` showed no secondary loss beyond noise, so no disposition was needed.

## 2026-12-13: quota-stopped-clone-salvage discharged; dispositions supersede stopped-run snapshots

- **Source:** Louis, in his own Claude Code session on 13 December 2026, during regulatory swarm run 20261213T223724Z-d11b48.
- **Owner's words:** “Owner clarification: the quota-stopped-clone-salvage request is obsolete. The interrupted Antigravity swarms subsequently underwent authorised preservation and continuation. Discharge the salvage needs_louis on my authority. Do not commission further salvage or research. Distinguish preservation from native retirement. Some original unspecified handles remain unretired despite their work being durably preserved. Do not falsely declare those handles retired. The durable regulatory correction is to let subsequent preservation and custody disposition records supersede immutable stopped-run snapshots in current-state sensing, without rewriting history or conflating preservation, retirement and scientific completion.”
- **Decision:**
  1. quota-stopped-clone-salvage is dropped with its `needs_louis` cleared, on the owner's authority. No salvage, rerun or research follows. The recovery runs 21bb5a, c85eb3, 7d6e7f and af92db preserved all 50 clones at exact origin refs.
  2. Preservation, native retirement and scientific completion are separate facts. The original e16abd (16), b6e122 (6) and fc222c (12) handles stay unretired as their records report. The four stopped run records are not edited.
  3. The correction is registered as stopped-run-disposition-supersession (priority 1, regulatory: custody, preservation, pressure-sensing). An append-only disposition record supersedes a stopped-run snapshot in current-state sensing, per handle, keeping preserved, retired and complete distinct.
- **Applies:** prospectively from 13 December 2026, to run records and the sensing that reads them.

## 2026-12-13: minimise CI latency in the release workflow

- **Source:** Louis, direct owner conversation in ChatGPT (RULES A4); observed 2026-12-13 at 23:31 UTC during 0.5.25 combined release validation.
- **Owner's words (verbatim excerpts):**

> But whenever we have some check that is running on a version of the code that has already had the same check run on it in an earlier stage. Basically the check is not a substantive check. It's just kind of like the process theatre. And this is really insidious because it often adds, you know, multiples of waiting to the entire process that are completely unnecessary and will never show anything different from what's already been seen. Of course, we want to catch mistakes, but we often see this happen in the release workflow when there's multiple steps, multiple PRs on the go. And nothing can actually have changed along the way. So it's a complete waste of time waiting for it.
>
> The second way is that in addition to completely wasted repetitive CI waiting, we also see like a kind of serial flow that is not necessary either. So for example, if there is a CI that's running and it's preventing or, you know, it's blocking the serial transition to the next step, where that next step is just a pre-flight check of some kind, there's actually no need to block on that waiting. Basically, if you've got some CI check that's running, you can leave it running even but after you merge it because the check is still going to run and finish. And that will allow you to move on to the pre-flight, you know, step after it. So you can get the best of both worlds by allowing it to, you know, complete and yet you maintain the process robustness by keeping an eye on the check that is still running perhaps on the step you just moved past as you proceed to let the pre-flight check run. And that basically means that you reduce the amount of time wasted by the serial task sequencing

The owner clarified that these are standing, not styling, instructions.

- **Decision:** apply the existing job-input equivalence and no-wait merge rules throughout the release path; begin independent prerelease validation as soon as its actual prerequisites are met, rather than serialising on release-wide CI. Already-running checks remain observed, and real late failures are dispositioned. Verified equivalent passing evidence is not a waiver. Pending new substantive acceptance or safety checks do not qualify a production merge; all applicable publication gates remain mandatory. Preserve real dependencies, including recalibration/retune before final preflight, and exact pins, frozen verdicts, ownership and the workstation lock.
- **Integration direction:** Louis, in the same direct owner conversation, subsequently instructed: “I didn't say add it as a proposed rule. Please merge that. I don't want to add yet more work”. Integrate this documentation amendment directly on his authority, without commissioning another review. This direction is specific to this amendment; it does not change O2 for other work.
- **Applies:** prospectively from integration (RULES D, A4, E2); RELEASING §2b and §3, OPERATIONS.md's merge and workstation signal procedures. No blanket permission to override mechanical enforcement or publish with pending substantive checks.

## 2026-12-14: close the gap between demonstrated research performance and shipped performance

- **Source:** Louis, in his own Claude Code session on 13–14 December 2026, with a preference swarm of 10.
- **Owner's words:** “I want to close the gap between demonstrated research performance and shipped production performance. The 6.42 GB/s fully paid OSF whole-block-pool result in #3246 should not simply remain a research high-water mark. I want the shortest legitimate path to delivering the beneficial components of that configuration to users. Audit and recover the existing result-to-release and completion-pressure mechanisms. In particular: Progress the exact whole-output first-touch candidate 0a276e1a through production validation and adoption, as I already authorised in #3257. Establish the production-adoption route for the improved PSHL whole-block pool with OSF, distinguishing it from the superseded configuration that received STOP in #2793. Benchmark the improved composition directly against the current shipped decoder, with matched corpus sizes, timing boundaries, core budgets and output contracts. Evaluate thread-dependent lookahead and worker-count tuning where the physical results justify it. Identify any other established, beneficial decoder results stranded between research and production. Every credible positive result must have a live, actionable path to production or an explicit evidence-based reason why it should not ship. A completed research claim must not extinguish its outstanding production obligation. Investigate why the existing result-to-release and performance-tradeoff-pressure mechanisms have not automatically carried these opportunities forward, including ambiguous recipe joins and terminal research claims with outstanding production work. Repair the existing mechanisms rather than creating another parallel coordination system. Do not delay the currently validated 0.5.25 release for these additional improvements. Prepare subsequent production candidates in parallel and release them at the earliest legitimate opportunity. Preserve correctness, memory safety, independent review, frozen scientific verdicts and production regression safeguards. The objective is faster released software, not more research records, administrative PRs or experimental feature flags. Use the swarm to execute this objective through to production.” On sizing: “10 fresh peers, subject to verified runtime headroom. Prioritise production implementation, adoption, independent review and integration over further exploratory research. Keep the existing 0.5.25 release holder independent and do not delay publication. Use existing claims and completion mechanisms rather than creating redundant administrative work. Ensure every outstanding production opportunity remains durably actionable after this swarm departs, including when physical benchmark results are still pending.”
- **Decision:** a standing production obligation. A credible positive decoder result (valid paired evidence of a primary wall-time gain) keeps a live, actionable path to production, or an explicit evidence-based reason not to ship, recorded on its existing claim. Marking the research claim `done` does not discharge it. The existing `result-to-release` and `performance-tradeoff-pressure` projections are to be repaired so they surface such results, including ambiguous recipe joins and terminal research claims with production work outstanding; no parallel coordination system. Named routes: whole-output first-touch `0a276e1a` (#3257, §2b/§2d); the PSHL whole-block pool with OSF (#3246), distinct from the configuration STOPped in #2793, through a matched comparison against the shipped decoder (equal corpus sizes, timing boundaries, core budgets and output contracts) and ordinary §1–2/C6 adoption; thread-dependent lookahead and worker-count tuning where the physical evidence justifies it. 0.5.25 is not delayed: changes that would stale its pinned evidence wait for its publication, and later candidates ship in the next legitimate release. Frozen verdicts, correctness, memory safety, independent review and every production gate stand.
- **Applies:** prospectively from 14 December 2026; RULES D. No gate relaxed; no new spend authority beyond standing workstation authority.

## 2026-12-14: peak RSS is a resource cost to weigh; throughput takes precedence (PERFORMANCE-POLICY §2 rule 4)

- **Source:** Louis, in his own Claude Code session on 14 December 2026, during preference swarm run 20261214T001920Z-157181, on learning that whole-output first-touch (`0a276e1a`, #3294) grows peak RSS 11–14% on `text` 4T and `random`.
- **Owner's words:** “Owner direction: throughput takes precedence over modest increases in peak RSS. The 18.2% wall-time reduction (22.2% throughput gain) from whole-output first-touch is substantially more valuable to me than avoiding an 11–14% peak RSS increase on text and random. I explicitly consider this measured memory trade-off acceptable, subject to verification of the absolute memory cost, bounded allocation behaviour and the remaining production safeguards. Do not require a large-output restriction or another optimisation round solely to eliminate this modest RSS increase. Advance #3294 through the shortest legitimate adoption route, including the required 20-thread coverage. Amend PERFORMANCE-POLICY §2 rule 4 prospectively to reflect my general preference: Elapsed time and throughput are the principal performance objectives. Peak RSS is a resource cost to weigh, not an automatic veto. The 10% RSS threshold should trigger reporting and proportionate assessment, not obstruction. Substantial primary throughput gains can justify modest memory increases across other corpora and thread counts. A speed improvement need not occur in the exact cell where memory increases. Assess absolute memory consumption, realistic hardware constraints and allocation scaling. Retain safeguards against genuinely excessive memory consumption and unbounded growth. Prefer shipping valuable improvements over spending further research time eliminating acceptable resource costs. Ensure that the adoption scorers, trade-off sensors and completion mechanisms actually implement this policy, rather than merely recording it in documentation. Preserve frozen experimental verdicts, correctness, memory safety, primary wall-time regression safeguards and independent review. This is standing policy direction, not a one-off exception. The distinction between memory safety and memory economy is essential. The former should remain uncompromising. The latter should be negotiable.” Also: “You are building a high-performance decompressor. It should not behave as though its primary design objective is minimising RAM consumption.”
- **Decision:**
  1. **#3294 (`0a276e1a`):** its measured RSS growth is owner-accepted, subject to verifying the absolute cost and bounded allocation and to every other production gate. No size restriction or further optimisation round is required for it. Review R1 (a 20-thread cell, the Python default on the i9) still applies.
  2. **PERFORMANCE-POLICY §2 rule 4 is amended prospectively** (this PR): elapsed time and throughput are the principal objectives; growth beyond 10% triggers reporting and proportionate assessment; it is accepted by rule given a substantial primary gain (rules 1–2, and at least 5% beyond noise on some primary cell, not necessarily where memory grows), bounded allocation (reserved and committed, not only RSS) and at most 64 MiB absolute per process; other bounded growth is weighed by the integrating author, who may refuse or defer genuinely excessive growth; unbounded growth, or anything not memory-safe under §1, is refused. Memory safety (§1, B5) is unchanged.
  3. **Implementation obligation:** adoption scorers, the trade-off sensor (`frontier/tools/performance_tradeoff.py`, whose `RSS_GUARD` currently reports any rss > 1.10 as a hard “memory guard”) and completion checks must implement the amended rule. Carried by the existing `performance-tradeoff-pressure` claim; no new coordination system.
- **Applies:** prospectively from 14 December 2026; RULES D. Frozen experimental verdicts, including those decided on the former rule 4, stand; production admission is separate. Independent review of the amendment required (O2).

## 2026-12-14: 0.5.26 production and release campaign

- **Source:** Louis, in his own Claude Code session on 14 December 2026, with a preference swarm of 6.
- **Owner's words:** “Preference for end-to-end production adoption and completion of the next performance release. Now that 0.5.25 is published and its post-release scaling confirms the improvement, I want the following existing obligations treated as one coherent production and release campaign: 1. Progress the whole-block pool with OutScratchFlat towards production adoption. The physical experiment registered in #3296 has returned PORT-WITH-DISPATCH, demonstrating 6.01 GB/s on Wikidata ×1 and 6.36 GB/s on Wikidata ×4 at 10 threads. Complete the formal readback and pursue the shortest legitimate implementation and validation path, including adaptive dispatch where the evidence requires it. 2. Complete production adoption of whole-output first-touch (#3294), following the demonstrated 22.2% throughput improvement. Complete independent review, queue its physical validation and progress it through the remaining production gates. Its previously measured memory trade-off is already accepted under my standing policy; do not reopen that decision unnecessarily. 3. Implement and validate the pinned-4 lazy 3/12 worker retune registered in #3308, which demonstrated a 32.9% wall-time reduction (49.1% higher throughput). Preserve the earlier text regression evidence and complete the required production validation. 4. Complete the existing result-to-release repair (#3305) and the outstanding mechanical implementation of my throughput-first memory policy, including reliable ingestion of fresh benchmark evidence. These mechanisms must carry production obligations forward rather than merely record them. Treat implementation, adoption, composition, recalibration, preflight, publication and reporting as connected parts of the same release flow. Aim to deliver these improvements together in 0.5.26 where their validation timelines permit. Measure their actual combined performance rather than assuming experimental gains compound. Do not indefinitely delay a validated improvement for another unfinished candidate. The existing 0.5.25 release custodian is completing its closeout independently. Avoid duplicating its work or making that closeout an unnecessary prerequisite for preparing subsequent candidates. Follow actual dependencies and independently acquire eligible work. Prefer production completion over further speculative research. Avoid redundant CI waits, unnecessary serial sequencing and additional administrative machinery. Preserve all scientific, correctness, memory-safety, independent-review, ownership and publication safeguards. Do not waive performance gates. Identify genuinely necessary owner decisions precisely, and apply existing standing decisions without requesting them again. Ensure outstanding production obligations remain durably actionable after departure, particularly when physical evidence is still pending. No refill or automatic successor.”
- **Decision:** the four named obligations form one 0.5.26 release flow: (1) the PSHL whole-block pool with OSF (#3296 PORT-WITH-DISPATCH): formal readback, then the shortest legitimate production implementation, with adaptive dispatch where the evidence requires it; (2) whole-output first-touch #3294: independent review, physical validation and the remaining production gates, its memory trade-off already accepted under PERFORMANCE-POLICY §2 rule 4 (2026-12-14 amendment) and not to be reopened without new evidence; (3) the pinned-4 lazy 3/12 worker retune (#3308): implementation and production validation, preserving the earlier text regression evidence; (4) the result-to-release repair (#3305) and the mechanical implementation of the throughput-first memory rule, including reliable ingestion of fresh benchmark evidence, so the mechanisms carry production obligations forward. 0.5.26 ships the candidates whose validation completes, measured as composed; it is not held indefinitely for an unfinished one. The 0.5.25 closeout is not a prerequisite for preparing these candidates and is not duplicated. Standing decisions (memory policy, workstation queue authority, no-wait merge rules) apply without being re-requested.
- **Applies:** prospectively from 14 December 2026; RULES D. No gate relaxed; no new spend authority beyond standing workstation authority; a preference, not an assignment.

## 2026-12-14: the product changelog is opt-in and user-facing

- **Source:** Louis, in his own Claude Code session on 14 December 2026, after the v0.5.25 GitHub Release failed on a 147,729-character changelog section.
- **Owner's words (excerpt):** “Changelog inclusion must be selective by default. Include only changes that materially matter to users of the software: Decompression performance and resource efficiency. Public API changes and new functionality. User-visible bug fixes and correctness improvements. Compatibility, platform support and distribution changes. Aggressively exclude internal development activity … Related implementation commits should be consolidated into a single meaningful entry … Make inclusion opt-in or otherwise reliably selective. For 0.5.25, replace the enormous generated changelog section with concise, curated release notes … Create the missing GitHub Release using those notes. Do not move existing tags, republish packages or repeat performance validation. Keep #3309's length safeguard as defensive protection … Apply the same editorial policy to both the normal release-plz publication path and the fallback release-notes workflow. Test that internal development commits do not leak … Implement this without introducing another elaborate administrative process, approval checkpoint or coordination subsystem. Do not delay the next performance release.”
- **Decision:** `release-plz.toml` includes a commit only by a `Changelog-{Performance,Feature,Fix,Compatibility}:` trailer and prints the trailer's text. GitHub release notes are the CHANGELOG section on both paths. `tests/test_changelog_policy.py` runs the pinned release-plz to check that nothing else leaks. RELEASING §5.4, §5c.4 and §6.1 now send evidence to the release delta, and OPERATIONS's squash rule says when to add a trailer. 0.5.25's notes are curated by hand. No tag, package or gate changes.
- **Applies:** prospectively from 14 December 2026; RULES D.

## 2026-12-14: rapid release cadence; 0.5.26 ships the three candidates together

- **Source:** Louis, in his own Claude Code session on 14 December 2026, during the 0.5.26 preference swarm.
- **Owner's words:** “I want all three performance improvements validated and shipped together in 0.5.26. Actively minimise the combined release’s critical path. Overlap independent checks, expedite outstanding reviews, queue physical validation promptly and reuse applicable evidence wherever legitimate. Avoid redundant CI waits and unnecessary serial sequencing. Combine validation where scientifically justified, preserving attribution and regression detection. Complete recalibration and final preflight on the combined production candidate. Please identify the actual critical path, remaining physical benchmark durations and earliest realistic publication time. I want to target completion within the next hour if technically feasible, without compromising substantive validation. Prioritise delivery over administrative activity. Preserve all existing correctness, safety and performance safeguards.” Then: “I want all three improvements validated and shipped together in 0.5.26, but I want releases to be fast. Keep validation proportionate. We already have substantial physical evidence for these candidates. Do not turn production adoption into another open-ended research programme. Reuse existing evidence and independent scrutiny wherever applicable. Perform the smallest substantive individual validation necessary for each change. Overlap independent reviews, CI and implementation. Avoid additional experimental variants, optional refinements and redundant measurements. Once all three candidates are accepted, perform one combined recalibration and final release preflight, then publish promptly. Do not let ancillary reporting, administrative work or unrelated improvements extend the release critical path. If a genuine regression appears, isolate and address it. Otherwise, proceed directly towards publication. I want rapid release cadence to be a standing engineering priority, alongside throughput, correctness and safety. Do not create another policy framework or coordination mechanism to implement this instruction. Apply it directly to the work underway. Report the shortest remaining critical path and its actual expected duration.”
- **Decision:** rapid release cadence is a standing engineering priority alongside throughput, correctness and safety. 0.5.26 ships the three performance candidates (the pool with OSF, whole-output first-touch #3294, the pinned-4 lazy 3/12 retune #3312) together: the smallest substantive individual validation each, reusing applicable evidence and independent scrutiny, then one combined recalibration and one final preflight on the combined candidate, then prompt publication. A genuine regression is isolated and addressed; otherwise no further variants, refinements or redundant measurements. No new policy framework or coordination mechanism.
- **Applies:** prospectively from 14 December 2026; RULES D. No gate relaxed; substantive validation, B5, independent review and every publication gate stand.

## 2026-12-14: incremental, architecture-aware §5c recalibration

- **Source:** Louis, in his own Claude Code session on 14 December 2026, during the 0.5.26 preference swarm.
- **Owner's words:** “Recalibration should evolve with the decoder architecture rather than be skipped. The existing sweep exercises BzReader::parallel_workers, whereas the new pool dispatch and first-touch assembly operate through decode_parallel. I want incremental, architecture-aware recalibration. Retain established calibration evidence for unaffected paths and measure the parameters and interactions genuinely affected by the new implementation. Reuse the production adoption screens wherever they already answer calibration questions. Do not introduce another exhaustive sweep or separate benchmark lifecycle. Adapt the existing §5c procedure accordingly, keeping the work proportionate and on the shortest legitimate path to shipping 0.5.26. Retain the final combined release preflight and ensure it covers the newly changed production paths.”
- **Decision:** §5c recalibration is not skipped when the architecture changes; it becomes incremental. Established calibration evidence is retained for unaffected paths (for 0.5.26, the `BzReader::parallel_workers` stream path, measured by the 0.5.25 recalibration at a69b94ad, from which #3312 derives); only the parameters and interactions the new implementation genuinely affects are measured (for 0.5.26, `decode_parallel`'s pool dispatch and first-touch assembly and their interaction), reusing the production adoption screens where they already answer those questions. No new exhaustive sweep or separate benchmark lifecycle: the existing §5c procedure is adapted. The final combined §3.5 preflight is retained and must cover the newly changed production paths, `decode_parallel` included.
- **Applies:** prospectively from 14 December 2026; RULES D; RELEASING §5c and §3.5 to be adapted accordingly through the ordinary route. No gate relaxed.

## 2026-12-14: Wikidata precedence; 0.5.26 admits the measured first-touch and pinned-4 text trade-offs; workload-weighted primary assessment

- **Source:** Louis, in his own Claude Code session on 14 December 2026, after the 0.5.26 release review (docs/journal/2026-12-14-release-0526-review.md, 63953a0b).
- **Owner's words:** “Owner decision: Wikidata throughput takes precedence over disproportionate, modest performance losses on text. The current release outcome is unacceptable from a product perspective. We have established approximately 49% higher throughput from the pinned-4 retune and 28% higher throughput from whole-output first-touch, yet both are being withheld because of comparatively minor text regressions. Wikidata is the principal workload I want this decoder to accelerate. Direct the release peers to undertake two coordinated interventions. 1. Immediate release recovery - I authorise the measured first-touch text trade-off. - Reconsider the pinned-4 retune's exclusion under the same workload-weighted reasoning. I want its established Wikidata throughput and memory gains secured. - Recover the whole-block pool where justified through proportionate adaptive dispatch. Its text regression is materially larger relative to its production Wikidata gain, so do not treat it as equivalent to the other two cases. - Preserve every historical benchmark verdict. These are owner-directed production admission decisions, not retrospective changes to experimental results. - Reuse applicable physical evidence and independent reviews. Avoid repeating measurements merely to obtain a different verdict. - Resume publication at the earliest legitimate opportunity. 2. Durable performance-policy correction Replace the absolute prohibition on primary performance losses with a workload-weighted, proportionate assessment. Wikidata should have explicit precedence over the generic text corpus. Consider relative throughput gains, absolute latency costs, workload importance, effect sizes, statistical confidence, CPU and memory costs together. A statistically significant regression is not automatically a product-level reason to reject an optimisation. Small costs on less important workloads must not routinely prevent substantially larger gains on the principal workload. Establish a clear delegated acceptance envelope for such trade-offs, reserving genuinely consequential regressions for my decision. Apply this consistently to adoption scorers, release preflight, recalibration and the trade-off sensor. Do not introduce a new administrative framework. Correctness, memory safety, bounded resource consumption and independent technical scrutiny remain uncompromising. Overlap the policy implementation with release recovery. Do not make publication wait for completion of every durable policy change where my explicit exception already authorises progression. Use the existing peers and coordination mechanisms. Prioritise execution, not additional deliberation. Report the revised candidate set, outstanding physical measurements, actual critical path and earliest realistic publication time.”
- **Decision:** Owner production-admission exceptions to PERFORMANCE-POLICY §2 rule 2 for 0.5.26: (1) #3294 whole-output first-touch, with its measured unpinned text loss (decode_parallel release screen at 87364978: text 2T 1.0322, 12T 1.0135, 20T 1.0328; about +0.3–0.6 ms per decode) against Wikidata 0.78 wall at 8–20T; (2) #3312 pinned-4 lazy 3/12, with its measured text loss (§3.5 preflight at 87364978: text 4T 1.0316 [1.0105, 1.0532]) against Wikidata −33% wall and −51% RSS pinned at 4T. Both are admitted on the evidence already measured at 87364978; restoring #3312 byte-identically (reverting #3334) returns `src/` and `tests/` to 87364978, so those bundles apply as they stand and no measurement is repeated. The pool dispatch (#3317, text 10T 1.158) is not covered: it may return only through a distinct, proportionate adaptive-dispatch registration judged on its own evidence. Every frozen verdict stands as recorded (FAIL, BLOCK, VALID FAIL); these are admission decisions, not changed results. Durably, §2 rule 2's absolute no-primary-loss rule is to be replaced through the ordinary route by a workload-weighted assessment with Wikidata above `text`, a delegated acceptance envelope, and owner sign-off reserved for consequential regressions, applied consistently in the adoption scorers, release preflight, recalibration scorer and trade-off sensor. Publication of 0.5.26 does not wait for that change.
- **Applies:** 0.5.26 admission from 14 December 2026; the policy change prospectively once merged; RULES D. Correctness, memory safety, bounded resources, B5 and independent review unchanged.
- **Observed:** RELEASING §3.5 release-preflight at the 0.5.26 pin 87364978 against py-0.5.25 (f09176f1), bundle sha256 a9a59212 re-verified: VALID FAIL on `text` at 4 threads, 1.0316 [1.0105, 1.0532], #3312's pinned-4 risk cell; Wikidata 4T 0.6702; every other cell within noise. The decode_parallel release screen at the same pin (bundle 2027a69e): `text` 2T 1.0322, 12T 1.0135, 20T 1.0328 (about +0.3–0.6 ms); Wikidata 0.78 at 8–20T. These verdicts stand as recorded.
- **Owner waiver (RELEASING §3.5):** the owner admits exactly these measured trade-offs for 0.5.26 at the candidate below against py-0.5.25, in his words:

> Wikidata throughput takes precedence over disproportionate, modest performance losses on text. … I authorise the measured first-touch text trade-off. Reconsider the pinned-4 retune's exclusion under the same workload-weighted reasoning. I want its established Wikidata throughput and memory gains secured. … Do not make publication wait for completion of every durable policy change where my explicit exception already authorises progression.

release-preflight-waiver: 87364978e979f9cd0d0d3293f3d8747b65dab44e f09176f144e4ae3069c69751bcee8a3cc5d9e1c3

The waiver covers only that candidate, or a head whose difference from it is entirely non-performance paths (as `find_owner_exception` checks), against that base. It covers no other cell, candidate or release.

## 2026-12-14: 6 GB/s Wikidata production campaign; benchmark fidelity; interactive whole-output History; 0.5.27

- **Source:** Louis, in his own Claude Code session on 14 December 2026, with a preference swarm of 6.
- **Owner's words:** “The next campaign has one principal performance objective: cross 6 GB/s on Wikidata through a genuine public production API, not merely a research driver. Independently acquire work towards the following priorities: 1. Deliver the 6 GB/s architecture. We have demonstrated 6.42 GB/s in research, but production streaming remains at 4.69 GB/s. The two whole-output pool adoption attempts (#3317 and #3340) failed. Preserve their frozen verdicts and investigate distinct mechanisms, particularly lent-block delivery through BzReader, the placed pool, and eliminating serial output-delivery bottlenecks. Read the relevant research evidence before selecting mechanisms. Do not repeat failed configurations. Actively pursue production integration rather than accumulating more isolated research wins. 2. Establish benchmark fidelity. Investigate the discrepancy between research, streaming and whole-output throughput. The whole-output harness serially hashes the returned buffer inside its timed region. Establish separately the public API return latency, output verification cost and total elapsed time. Use matched timing boundaries when comparing architectures. Preserve byte-exact validation outside the timed region where appropriate. Do not manufacture higher throughput through selectively excluding real production costs. 3. Fix the benchmark History interface. The whole-output results added in #3347 are static tables, not the interactive view I requested. Add whole-output decode_parallel as a selectable mode in the existing interactive History chart, alongside streaming release scaling. Maintain independent, comparable histories, with absolute MB/s, thread-count scaling and release comparisons. Make this a permanent part of release benchmarking. Verify the actual deployed interface in a fresh and returning browser profile, including switching between views. The presence of static tables is not completion. 4. Complete outstanding release housekeeping. Correct the missing 0.5.26 changelog and incorrect GitHub Release notes. Resolve #3318's outstanding review and the stale architecture-panel lock file. Keep these tasks off the performance critical path. Operating direction - Apply the newly merged workload-weighted performance policy (#3339). Wikidata throughput is the principal objective. - Preserve correctness, memory safety, bounded resource consumption and independent scrutiny. - Prioritise rapid production delivery and substantive measurements. - Reuse applicable evidence, overlap independent work and avoid redundant CI or workstation runs. - Do not create additional administrative mechanisms. - Independently acquire work through the existing preference swarm machinery. - Publish 0.5.27 promptly when substantive improvements are validated. Do not hold a worthwhile release merely because the 6 GB/s objective remains outstanding. Report concrete measured throughput, production adoption status, outstanding blockers and the shortest remaining path to release. Success means improvements users can actually access, with benchmark results visible in the interactive History page.”
- **Decision:** one campaign whose principal objective is ≥ 6 GB/s on Wikidata through a public production API (not a research driver), with four strands: (1) the 6 GB/s architecture: distinct mechanisms from the failed whole-output pool adoptions #3317 and #3340, whose frozen verdicts stand; candidates named are lent-block delivery through `BzReader`, the placed pool, and removal of serial output-delivery bottlenecks; read the research evidence first, repeat no failed configuration, and carry winners into production; (2) benchmark fidelity: measure public-API return latency, output verification (hashing) cost and total elapsed time separately, compare architectures only at matched timing boundaries, keep byte-exact validation (outside the timed region where appropriate) and exclude no real production cost; (3) whole-output `decode_parallel` becomes a selectable mode of the existing interactive History chart beside streaming release scaling, with independent comparable histories (absolute MB/s, thread scaling, release comparison), a permanent part of release benchmarking, verified on the deployed page in fresh and returning browser profiles including view switching; static tables (#3347) do not complete it; (4) release housekeeping off the critical path: the missing 0.5.26 changelog, the incorrect GitHub Release notes, #3318's outstanding review and the stale architecture-panel lock file. The workload-weighted policy (#3339) applies with Wikidata principal. 0.5.27 is published promptly once substantive improvements are validated, not held for 6 GB/s.
- **Applies:** prospectively from 14 December 2026; RULES D. A preference, not an assignment; no gate relaxed; no new administrative mechanism; no spend authority beyond standing workstation authority; no refill or successor.

## 2026-12-14: #3366 four-thread Wikidata trade-off accepted; adopt #3366 and #3364; publish 0.5.27 tonight

- **Source:** Louis, in his own Claude Code session on 14 December 2026, custodian of preference swarm `20261214T200733Z-5d1783`.
- **Owner's words:** “I authorise #3366's measured four-thread Wikidata trade-off. A 1.9 ms cost at 4T is acceptable against the substantial throughput gains at 10–20T, particularly at the default thread count. The public in-memory reader #3364 has now crossed 6 GB/s with both output contracts achieving ADVANCE. Prioritise production adoption of both candidates and publication of 0.5.27 tonight. Preserve the frozen verdicts, reuse applicable evidence, complete the necessary integration and release gates, and avoid further speculative optimisation before publication. Ensure the 6.30 GB/s milestone is prominently documented in the release notes and benchmark History, with the precise API, corpus size and measurement contract. We have achieved the campaign's principal objective. Focus on delivering it to users now.”
- **Decision:** (1) PERFORMANCE-POLICY §2 rule 2 owner exception for #3366 at `1a9770b6e231c0d847b8c159b0616e92f2dc6011` only: the i9 §2c screen's frozen OWNER verdict (#3373; Wikidata 4T API 1.0211 [1.0059, 1.0365], about +1.9 ms of 97 ms, against 0.9153 / 0.8619 / 0.8644 at 10 / 12 / 20T) is accepted as a trade-off; the verdict itself stands unrelabelled. This discharges `needs_louis` on `whole-output-parallel-placement-production`. (2) Production adoption of #3364 (`BzReader::parallel_in_memory`, at `c1e36815d5429760389a7a2f28b4679474e6da32`), whose i9 screen `bench-pool-lent-bzreader/20261214T210136Z-c1e36815d542` (evidence `pool-lent-bzreader/run-20261214T210141Z`, sha256 `50b85395…3ec86`) read VALID with IM/SH and IML/SHL both ADVANCE, under the ordinary integration gates. (3) Publish 0.5.27 tonight through the ordinary release gates, reusing applicable evidence. (4) The release notes and benchmark History state the 6.30 GB/s milestone prominently with its exact API, corpus and contract: Wikidata x4 cell (838,800,784 bytes decompressed, 1,724 blocks, output hash `02949df2…3577bf`), 10 requested threads (nine pool workers), `BzReader::parallel_in_memory` read through the lent `fill_buf` contract (arm IML), median wall 0.1332 s, 6.30 GB/s against 5.45 GB/s for the shipped `BzReader::parallel` through the same contract (ratio 0.8654 [0.8624, 0.8683]); through `Read` (IM/SH) 6.23 against 5.43 GB/s; i9, 12 rounds, frozen rule in `research/composition-probes/pool-lent-bzreader/`.
- **Applies:** these two candidates at their pins and the 0.5.27 release only. No other cell, candidate or release; no gate relaxed beyond the named exception; B5, correctness, exact-head CI and release gates unchanged; no further speculative optimisation before publication; no refill or successor.

## 2026-12-14: in-memory reader History mode; the 6.30 GB/s milestone shown graphically; permanent release benchmarking of the public in-memory API

- **Source:** Louis, in his own Claude Code session on 14 December 2026, custodian of preference swarm `20261214T200733Z-5d1783`, after the 0.5.27 release was admitted (#3375).
- **Owner's words:** “The 6.30 GB/s milestone must also be visible graphically in the interactive History chart, not merely in a written milestone section. Add an in-memory reader benchmark mode, with standard Read and lent-block delivery curves, matched reference results, corpus-size selection and measured thread counts. Keep these results distinct from existing streaming and whole-output histories. Make the new public API a permanent part of release benchmarking. Do not delay 0.5.27 publication for this documentation work, but complete it as part of the release's History follow-up and verify it live.”
- **Decision:** (1) the interactive History chart gains a distinct in-memory reader mode for `BzReader::parallel_in_memory`, with two delivery curves, standard `Read` and lent-block `fill_buf`, each against its matched reference result (the shipped `BzReader::parallel` through the same contract), with corpus-size selection and the measured thread counts; the 6.30 GB/s milestone (Wikidata x4, 838,800,784 bytes, 10 requested threads, lent `fill_buf`) is visible in that chart. (2) These results stay separate from the existing streaming and whole-output `decode_parallel` histories; no series is merged or relabelled. (3) `BzReader::parallel_in_memory` becomes a permanent part of release benchmarking, recorded at every release from 0.5.27 on. (4) 0.5.27 publication is not delayed; this is completed as the release's History follow-up and verified on the live site.
- **Applies:** prospectively from 14 December 2026. Frozen verdicts and existing histories unchanged; ordinary integration, measurement-fidelity and site verification gates apply; standing workstation authority only; no refill or successor.

## 2026-12-14: 0.5.27 RELEASING §3.5 owner waiver for the measured Wikidata 16T streaming regression

- **Source:** Louis, in his own Claude Code session on 14 December 2026, custodian of preference swarm `20261214T200733Z-5d1783`, on the release holder's request (#3379).
- **Observed:** RELEASING §3.5 release-preflight `bench-release-preflight/20261214T214849Z-052a8b5aa436` (queued at 052a8b5a, measuring the 0.5.27 candidate 0e5fb4d9 = #3366 + #3364) against py-0.5.26 (1aa84807); evidence `release-preflight/20261214T214854Z`, bundle sha256 `912cd77c…` re-verified: frozen verdict VALID FAIL, "primary wall regression: Wikidata wall loss beyond noise: wikidata 16T 1.0131 [1.0011, 1.0252]" (+1.31%, streaming `BzReader::parallel`); every other cell within noise or the secondary allowance (Wikidata 10T 1.004, 12T 1.024 [0.963, 1.088], 20T 0.991). The VALID FAIL verdict stands, unrelabelled.
- **Owner waiver (RELEASING §3.5):** the owner admits exactly this measured regression for 0.5.27 at the candidate below against py-0.5.26, in his words:

> I authorise the RELEASING §3.5 owner waiver for 0.5.27's measured 1.31% Wikidata regression at 16T. This is proportionate to the substantial new public API throughput gains. Record the exact-pin waiver, preserve the frozen VALID FAIL verdict, and proceed directly to publication. Do not repeat the benchmark or revert either optimisation. Complete the remaining release checks, publication and History follow-up promptly.

release-preflight-waiver: 0e5fb4d948780a96394e804b0ffba792c6ca1cad 1aa8480793b086a26ffe10a29a7dc7b3378e2728

The waiver covers only that candidate, or a head whose difference from it is entirely non-performance paths (as `find_owner_exception` checks), against that base. It covers no other cell, candidate or release. No repeat of the gate and no revert of #3366 or #3364; the 16T figure is disclosed in the 0.5.27 release notes.
- **Applies:** 0.5.27 publication only; RULES D. Correctness, memory safety, B5, exact-head CI and the remaining release checks unchanged.

## 2026-12-15: overnight delivery from preserved research; successive releases from 0.5.28

- **Source:** Louis, in his own Claude Code session on 15 December 2026, with a preference swarm of 6.
- **Owner's words:** “Overnight objective: recover outstanding research gains and preserved implementations, convert them into production improvements, and publish successive releases starting with 0.5.28. We have achieved 6.30 GB/s through a public API in 0.5.27. There is substantial unfinished implementation work already available. Prioritise realising that value over generating additional exploratory research. Priority opportunities 1. Single-thread adaptive routing (#3047, u10-one-thread-port-production). Complete the existing production candidate, update it against current master, obtain independent review, run its physical adoption screen and ship if accepted. Earlier physical evidence showed 5.7% lower wall time and 36.5% lower peak memory. 2. Python output-copy elimination (python-zero-extra-copy). Recover the existing prototypes and establish which improvements remain applicable after 0.5.27. Prioritise eliminating redundant whole-output copies and allocations. Preserve existing Python API and wheel compatibility unless I explicitly authorise a change to distribution policy. Earlier prototypes demonstrated substantial wall-time and memory savings. 3. Two-/three-thread adaptive routing (low-thread-open-unification). Recover the preserved worker-only implementation on build/low-thread-open-two-three. Complete its physical transfer and production adoption. Preserve the earlier scoped STOP verdict; this is the distinct worker-only rescue. 4. Compact 8-bit symbol handover (u8-syms-handover-build). Recover the preserved implementation at ffac2b97 and reconcile it with the current decoder. This is a cross-stage opportunity affecting scanner CPU, worker CPU and shared cache pressure. Pursue physical validation and production adoption. 5. Direct-placement pool (#2835, src/placed.rs). Revisit the existing exact research implementation in light of 0.5.27's parallel output placement and public in-memory pool. Establish whether a distinct direct-placement mechanism can eliminate remaining output-delivery costs. Do not repeat the failed #3317 or #3340 configurations. 6. Native ARM SIMD (aarch64-neon-pmull-kernels). Recover the preserved NEON/PMULL implementation, update it against current master and advance it through applicable correctness and native performance validation. Do not claim native performance gains from emulation. Release cadence * Publish 0.5.28 as soon as a worthwhile coherent set of improvements is validated. * Continue towards 0.5.29 and subsequent releases as additional candidates mature. * Do not hold validated improvements indefinitely for less mature candidates. * Overlap implementation, independent review, CI, workstation preparation and release preparation. * Reuse applicable evidence. Apply incremental, architecture-aware recalibration. Measure actual composed execution rather than adding isolated speedup percentages. * Keep the physical workstation supplied with consequential, proportionate measurements. Avoid redundant screens, unnecessary CI waits and speculative variants. * Apply the existing workload-weighted performance policy, with Wikidata throughput the principal objective. Preserve frozen verdicts, correctness, memory safety, bounded allocation and independent scrutiny. * Where a material owner decision is genuinely required, preserve the exact evidence and decision request and continue independent eligible work. Operating direction Use the existing preference swarm, acquisition, continuation and release machinery. These opportunities are preferences, not assignments to particular peers. Do not create new administrative systems or undertake another broad policy redesign. Read the current claims, source, preserved branches, evidence and dead ends before acting. Reconcile stale records with what has actually shipped. Extend the search to other substantial, evidenced but unproductionised improvements where appropriate. Carry each successful candidate through production integration, release publication, package verification and the interactive benchmark History follow-up. Keep streaming, whole-output and in-memory performance contracts distinct. Within the authorised overnight operating period, continue making substantive progress rather than stopping at a prototype, research report, queued benchmark or merged implementation. Success is measured by improvements actually delivered to users. In the morning, report: * Releases published and verified. * Concrete throughput, latency and memory improvements. * Outstanding production candidates and their exact blockers. * Remaining opportunities towards 10 GB/s. * Any decisions that require my attention. Prioritise delivery, preserve scientific integrity, and extract the value of the substantial research investment already made.”
- **Decision:** one overnight delivery campaign whose aim is user-visible production improvements from existing preserved work, published as successive releases from 0.5.28. Preferred opportunities, in the owner's order and as preferences only: (1) `u10-one-thread-port-production` (#3047): refresh on master, independent review, physical adoption screen, ship if accepted; (2) `python-zero-extra-copy`: recover prototypes, re-establish what still applies after 0.5.27, eliminate redundant whole-output copies and allocations within the existing Python API and abi3 wheel policy (a distribution-policy change still needs the owner); (3) `low-thread-open-unification`: the worker-only rescue preserved on `build/low-thread-open-two-three`, physical transfer and adoption, with the earlier scoped STOP verdict preserved; (4) `u8-syms-handover-build` at `ffac2b97`: reconcile with the current decoder, physical validation and adoption; (5) the direct-placement pool (#2835, `src/placed.rs`) re-examined against 0.5.27's parallel placement and public in-memory pool, without repeating #3317 or #3340; (6) `aarch64-neon-pmull-kernels`: refresh, correctness and native (never emulated) performance validation. Release 0.5.28 as soon as a worthwhile coherent set is validated and continue to 0.5.29 and beyond; do not hold validated improvements for less mature ones. Measure composed execution, reuse applicable evidence, keep the workstation supplied with proportionate consequential runs, apply the workload-weighted policy with Wikidata principal, and keep streaming, whole-output and in-memory contracts distinct. Each successful candidate is carried through integration, release publication, package verification and the interactive History follow-up. Owner-only decisions go to `needs_louis` with exact evidence while independent work continues.
- **Applies:** prospectively from 15 December 2026 for the overnight operating period; RULES D. A preference, not an assignment; frozen verdicts, correctness, memory safety, bounded allocation, B5 and independent scrutiny unchanged; no gate relaxed; no new administrative mechanism; no distribution-policy change; standing workstation authority only; no refill or successor.

## 2026-12-15: 0.5.28 RELEASING §3.5 owner waiver for two measured, non-replicating high-thread Wikidata regressions

- **Source:** Louis, in his own Claude Code session on 15 December 2026, custodian of preference swarm `20261215T005722Z-77f5d2`, on the release holder's request (#3407, #3408).
- **Observed:** two frozen RELEASING §3.5 release-preflights of the same decoder code against py-0.5.27 (`ea0bbacc`) each read VALID FAIL on a different high-thread Wikidata cell (streaming `BzReader::parallel`), neither of which replicated in the other run nor runs the changed code (only the one-thread `Seq` path and the Python whole-output handover changed): run 1 at `2a34e816`, Wikidata 20T 1.0150 [1.0003, 1.0299] (+1.50%; run 2 1.0060); run 2 at `bb6d710c`, Wikidata 12T 1.0590 [1.0176, 1.1021] (+5.90%; run 1 1.0050). Wikidata 1T replicated at 0.7397 / 0.7380 with peak RSS 0.591. Evidence: `frontier/deltas/2026-12-15-release-0-5-28-preflight-fail.md` and `frontier/deltas/2026-12-15-release-0-5-28-preflight-2.md`. Both VALID FAIL verdicts stand, unrelabelled.
- **Owner waiver (RELEASING §3.5):** the owner admits exactly these measured regressions for 0.5.28 at the candidate below against py-0.5.27, in his words:

> I authorise the exact-pin RELEASING §3.5 waiver for 0.5.28: release-preflight-waiver: bb6d710c4fd85d3ce86f38f2e301868ea7b6a72a ea0bbacc1cbfcb5c03529b6dd688798c67143fc4. Record this in docs/journal/decisions.md. Preserve both frozen VALID FAIL verdicts and disclose the measured regressions. Proceed directly to publication without another preflight. Expedite the independent safety reviews of #3399 and #3397 in parallel with publication. Integrate #3405 and the accepted candidates promptly after 0.5.28, targeting 0.5.29. Repair #3402's statistical validity rule prospectively before collecting data. Recover the direct-placement investigation as subsequent work without delaying the mature candidates. Continue the existing successive-release campaign. Prioritise production delivery over administrative activity.

release-preflight-waiver: bb6d710c4fd85d3ce86f38f2e301868ea7b6a72a ea0bbacc1cbfcb5c03529b6dd688798c67143fc4

The waiver covers only that candidate, or a head whose difference from it is entirely non-performance paths (as `find_owner_exception` checks), against that base. It covers no other cell, candidate or release. No third preflight and no revert of #3047 or #3394; the 20T (+1.50%) and 12T (+5.90%) figures are disclosed in the 0.5.28 release notes.
- **Further direction:** (1) independent B5 safety reviews of #3399 (AVX2 u8 handover) and #3397 (aarch64 NEON/PMULL) proceed in parallel with publication; (2) #3405 and the accepted candidates integrate promptly after 0.5.28, targeting 0.5.29; (3) #3402's statistical validity rule (an all-cells A/A-contains-1 gate that invalidates about 40% of null bundles) is repaired prospectively before any data is collected; (4) the direct-placement investigation (#2835, `src/placed.rs`) is recovered as subsequent work without delaying mature candidates; (5) the successive-release campaign continues, with production delivery prioritised over administrative activity.
- **Applies:** 0.5.28 publication at the pin above; the further direction prospectively from 15 December 2026. RULES D. Correctness, memory safety, B5, exact-head CI and the remaining release checks unchanged; no other gate relaxed.

## 2026-12-15: release benchmark ready tags wait for every release reference their recipe needs

- **Source:** Louis, in his own Claude Code session on 15 December 2026, custodian of preference swarm `20261215T090656Z-3f81dd`.
- **Observed:** the 0.5.28 RELEASING §5 scaling attempt `bench-release-scaling/20261215T093017Z-233673b9a921` (args `v0.5.28 py-0.5.27`) started at 09:30:17Z and ended `failed`, exit 1, at 09:30:25Z; the annotated `v0.5.28` tag (→ `233673b9`) was created by Deploy Release at 09:30:25Z and the GitHub Release published at 09:30:26Z. `ready/bench-release-scaling` was issued before a reference its recipe resolves existed on origin. No measurement was taken. Receipts on `origin/evidence` (`497d9a2d`, `1104d73f`). The attempt was re-armed at master `0282dbd5` (#3422, delta `2026-12-15-release-0-5-28-published.md` on #3424).
- **Owner's words:**

> Good catch on the scaling benchmark race. Please make the prevention durable: release benchmark ready tags must only be issued once all release references required by their recipes exist on origin and resolve to the expected commits. Enforce this mechanically in the release workflow, with regression coverage, rather than relying on publication timing. Continue the existing recovery and verify all three History results.

- **Decision:** every issuer of a `ready/<recipe>` tag (the `run-signal.yml` manual `ready` path and `bench/run_requests.py reconcile`, and any release-workflow step that queues §5 runs) refuses, fail-closed, unless each release reference the queued row's `args=` names exists on origin and peels to the commit the row expects. Timing between tag creation and queueing is not a safeguard. Regression coverage includes the observed race (reference absent at issue time), a reference at the wrong commit, and the passing case. Claim `release-ready-ref-gate`. The existing 0.5.28 recovery continues under `release-0-5-28-history`: read back and verify all three §5 results (release scaling, whole-output `decode_parallel`, in-memory reader) and confirm each shows live on History.
- **Applies:** prospectively from 15 December 2026; RULES D. Tightens a workstation signal gate only (fail-closed); no measurement, verdict or frozen record changes; standing workstation authority unchanged.

## 2026-12-15: one-off owner exception to RELEASING §3.5 for 0.5.29's #3458 test-and-bench-infrastructure changes; the existing dispatch ships unchanged

- **Source:** Louis, in his own session on 15 December 2026, relayed verbatim by the custodian of preference swarm `20261215T102218Z-010f09` (message to the 0.5.29 release holder, 14:12Z), and confirmed directly to the release holder in its session at about 14:20Z.
- **Observed:** the 0.5.29 candidate `dc53aebf` has a VALID PASS §3.5 preflight against v0.5.28 (`release-preflight/20261215T120824Z`, sha256 `4b1a3161596397e5dd4d49aed97d4d04544abc1f2c70874648e45da914912ff7`) and a valid repaired §5c recalibration (`recalibrate-0529/run-20261215T124412Z`, sha256 `dcfeebe6ee2d1aa955dc9140974c3ae1c9c75b5cce5e90840414ab2824f8a811`; 43 cells, none adopted). Master then moved by #3458 (`b3770017298f`), whose only performance-relevant paths per `release_preflight.py` (fail-closed) are `.github/workflows/bench.yml`, `.github/workflows/test.yml` and `.just/bench.just`. Audited: they add `ab` arm validation and legacy-driver handling to the Benchmark workflow, a recipe-validation job and a test line to Test, and bench recipes (pipeline-levers, telemetry check, validate-bench-pipeline-levers, bench-pool-ideal-delivery); they build only example, bench and fuzz targets, never the shipped crate or wheels. `src/`, `Cargo.toml`, `Cargo.lock`, `python/`, `pyproject.toml` and `.github/ci_scope.py` are byte-identical between `dc53aebf` and `b3770017`. The shipped in-memory dispatch against its forced stream path (dispatch family of the recalibration): the frozen scorer reads NOT ADOPTED at 10, 12, 16 and 20 threads; the pool is faster on Wikidata ×4 by 6–10% and the stream path is faster on text by 5–8% at about 13% more peak memory.
- **Owner's words:**

> I approve option C, a one-off owner exception under RULES D/E2 and RELEASING §3.5, covering exclusively the performance-pin invalidation caused by the audited changes to .github/workflows/bench.yml, .github/workflows/test.yml and .just/bench.just in #3458. Bind the exception to the exact audited post-#3458 candidate SHA and the exact 0.5.28 base SHA. Retain the existing valid preflight and repaired recalibration evidence. No further physical measurement is required for these changes. I also approve shipping the existing dispatch unchanged. Accept the frozen scorer's verdict and explicitly record the text-corpus performance and memory trade-off. Carry workload-sensitive dispatch forward as a separate research opportunity. Proceed immediately through #3459 integration, exception recording, verification, Deploy Release, registry verification and the normal post-release scaling checks. This exception is specific to 0.5.29 and these audited changes. It establishes no standing exemption for future releases. Any additional performance-relevant change requires fresh assessment. Prioritise publication. Do not wait for unrelated research or infrastructure improvements.

- **Decision:** the exception covers RELEASING §3.5 for 0.5.29 only, bound to candidate `b3770017298f3418def43242cd04c4d6223c5206` (the #3458 merge) and base `233673b9a921fdf589c1304f24b2674f936a2fc5` (v0.5.28): `release-preflight-waiver: b3770017298f3418def43242cd04c4d6223c5206 233673b9a921fdf589c1304f24b2674f936a2fc5`. It excuses only the staleness of the retained preflight and recalibration evidence caused by those three audited paths. It is not a standing exemption: any further performance-relevant change after `b3770017` needs fresh assessment (the verifier admits later commits only if every changed path is non-performance). The existing dispatch (`BzReader::parallel_in_memory`, the pool from ten unpinned threads) ships unchanged; the text-corpus trade-off above is the recorded cost, and workload-sensitive dispatch is a separate research opportunity, not a 0.5.29 change.
- **Applies:** 0.5.29 only; RULES D and E2. No measurement, verdict or frozen record changes; no change to `bench/release_preflight.py`.

## 2026-12-17: the Qbase production screen accepts the discussed Wikidata-for-text-x8 trade on both clocks

- **Source:** Louis, in his own Claude Code session on 17 December 2026, to the 0.5.33 release holder (`release-0-5-33`).
- **Observed:** 2026-12-17, about 13:00 UTC, in answer to independent registration review 6391369481 of #3615.
- **Owner's words:**

> My existing Qbase-specific decision stands: I accept the approximately 8% Wikidata API improvement in exchange for approximately 2.5–2.8% text ×8 regression. Fixed benchmark input-reading and output-verification overhead must not invalidate that decision. Preserve correctness and confirmed Wikidata regression protections. Record the decision under the normal repository procedure.

- **Decision:** for the 0.5.33 Qbase production screen only (`docs/journal/2026-12-17-qbase-production-screen-registration.md`, clause 3), when a clock's ordinary PERFORMANCE-POLICY §2 rule 2 envelope falls short, the trade is accepted if the 10-thread Wikidata x4 API point is at most 0.92 with its upper bound below 1, no Wikidata cell has a confirmed loss on either clock (API or process wall), the only confirmed text loss on either clock is text x8, and no text point exceeds 1.0277. The harness's fixed single-threaded input read and final hash, which dilute the process wall of the large Wikidata cells, do not by themselves invalidate it.
- **Applies:** that screen of that candidate only; RULES D. It changes no repository-wide policy, and waives no Wikidata loss, correctness, memory-safety, B5, review, §5c, §3.5 or later release gate.

## 2026-12-17: the Qbase production screen runs without a further independent review; the i9 verdict still gates the release

- **Source:** Louis, in his own Claude Code session on 17 December 2026, to the 0.5.33 release holder (`release-0-5-33`).
- **Observed:** 2026-12-17, about 14:30 UTC, after the independent reviewer's quota was exhausted.
- **Owner's words:**

> this is too slow. my codex quota ran out. there can no longer be a review from it. i need you to expedite this. the rules are for autonomous usage and i am now overriding that as a direct owner command to expedite. give ETA for how fast we can get this shipped. this does not mean i want to ship something which may introduce a performance regression: I still want the i9 run before we cut the release to ensure we do not ship a perf that is worse!

- **Decision:** the `bench-qbase-production-screen` ready signal for the #3612 candidate may be set by the manual dispatch of `run-signal.yml` without a review at the final head and without waiting for every CI job (the signal's own admission, a green `ab-recipe-validation` on the exact pin, remains). The independent reviews that exist (6391574302 at `3f13de9e4d`, 6392627996 at `7abfc71ec9`, 6391369481 and 6392614011 on the registration) stand; the remaining delta (a Miri test reaching the tour through the direct attempt, its CI selection check, a lint exclusion) is test and CI only, and its CI must pass before merge. The frozen registration and its scoring rule are unchanged: a screen that is not a PASS blocks the merge and the release. The §5c and §3.5 gates, exact-head CI before merge, and every correctness and B5 requirement are unchanged.
- **Applies:** the 0.5.33 Qbase candidate only; RULES D. It waives the review gate of the ready signal and of the merge for the test-and-CI-only delta above, and nothing else.

## 2026-12-17: no CPU identity in the library; the double decode above 1 GiB fixed by supporting large outputs

- **Source:** Louis, in his own Claude Code session on 17 December 2026, as an owner direction, then an amendment in the same session.
- **Observed:** 2026-12-17 at 16:46 UTC, the amendment at 16:48 UTC, with master at `f49c30fa` and the v0.5.33 candidate frozen at `c85b6d2c`.
- **Owner's words:**

> Owner direction. Two separate claims and PRs. Do not merge src/ changes until v0.5.33 is tagged: its candidate is frozen at c85b6d2c. 1. Remove CPU identity from the library. No production decision in src/ may depend on CPU vendor, family, model or name. Inventory every use of SERVICE_NAME, SERVICE_CPU, service_target, i9_profile and measured_i9, and everything they gate. Replace them with general properties: instruction sets, physical cores, cache size, affinity, quota, and observed input properties. Don't disguise the i9 as an exact cores-plus-cache match. Add a test that fails if CPU identity returns. Record this direction in decisions.md and amend PERFORMANCE-POLICY's hardware-gating paragraph. Measure on the i9 and at least one different CPU. Report any i9 loss to me before merging; don't restore the check to avoid it. 2. Fix the double decode above 1 GiB. In src/placed/contiguous/budget.rs, capacity is clamped to MAX_OUTPUT, so "capacity > limit" never refuses. Larger outputs fill 1 GiB, are discarded, then decode again. Present since 0.5.31. Prefer supporting large outputs safely over only refusing early. The estimate is an upper bound, so inputs accepted today must stay accepted. Add a test with a small injected limit, and benchmark an output above 1 GiB.

> AMENDMENT: Use only the i9 and the existing free CI runners; do not rent or provision any machine. On the i9, measure the full machine and also runs restricted to 4, 6 and 8 physical cores. On CI, run the general rule at the thread counts its CPUs allow and compare it with the current route. Where the evidence doesn't support the new route, for example at low core counts, choose the older route by a general property such as core count, never by CPU identity. State in the changelog that other CPUs with ten or more cores are unmeasured, and how a user can select a different plan.

- **Decision:** two claims and two PRs, neither merged before v0.5.33 is tagged.
  1. `cpu-identity-free-dispatch`: the library reads no vendor, family, model or name (no `/proc/cpuinfo`, no CPUID identity leaves). The i9-gated cells become general rules on affinity shape, physical cores, the AVX2 and carry-less-multiply kernels, and the CPU quota, with a core-count threshold below which the older route stays. `tests/cpu_identity.rs` guards it. PERFORMANCE-POLICY's hardware-gating paragraph is replaced by the general-properties rule. Any i9 loss is reported to Louis before merge, and the identity check is not restored to avoid one.
  2. `contiguous-large-output`: the direct contiguous route reserves its whole upper-bound estimate (lazily zeroed pages) and grows between epochs instead of filling 1 GiB, discarding it and decoding again. Every input it accepted before stays accepted.
- **Applies:** `src/`, `docs/team/PERFORMANCE-POLICY.md` §2's hardware-gating paragraph, and how future machine-specific routes are gated. Measurement: the i9 and the existing free CI runners only.

## 2026-12-17: releases drop the settle before every run if the i9 finds it clean, and chain sweep to preflight to Deploy Release

- **Source:** Louis, in his own Claude Code session on 17 December 2026 (`release-settle-and-chain`).
- **Observed:** 2026-12-17, about 17:15 UTC.
- **Owner's words:**

> Do not touch the 0.5.33 release, its recipes or its i9 runs. Queue any i9 work after them, and merge nothing until v0.5.33 is tagged. Remove the cause of slow releases: the 2-second settle before every measurement. It is about 57 of the sweep's 63 minutes and 25 of the preflight's 28. The i9 clock-modes verdict (28 November) found settle 0 as clean as settle 2.
>
> Test --settle 0 against --settle 2 on identical builds at 1, 4, 8, 10 and 20 threads, pinned and unpinned, on Wikidata and text. Check for false differences, spread, clock speed and heat. Keep the check for other busy processes, but don't make it sleep before every run. If it is clean, switch the preflight, screen, sweep and History recipes. If only some cells need a pause, pause only there.
>
> Then start the preflight automatically when its prerequisites pass, and the release when the preflight passes.

- **Decision:** the settle the release recipes use is `bench/settle_policy.json`, which changes only to the proposal of the frozen comparison `docs/journal/2026-12-17-settle-zero-registration.md` (until then, 2 s). The release chain (`bench/release_chain.py`, RELEASING §3.6) sets the preflight's ready signal once an armed release's gates pass and its §5c sweep reads as no adoption, and dispatches Deploy Release once the preflight's receipt makes Deploy Release's own verifier allow it. No measurement threshold, §5c or §3.5 rule, review requirement or verdict is relaxed; an adoption, VOID, VALID FAIL or unreadable input stops the chain for an agent.
- **Applies:** every release after 0.5.33; RULES D and E2. Nothing merges before v0.5.33 is tagged, and the 0.5.33 release's recipes and runs are unchanged (the policy reaches only an `ab` with bench 3.10.0's gate).

## 2026-12-18: StreamDecoder lends decoded blocks through a Drop-recycling BlockGuard

- **Source:** Louis, in his own Claude Code session on 18 December 2026, answering the `stabilise-read-block` claim's `needs_louis`.
- **Observed:** 2026-12-18, about 22:00 UTC.
- **Owner's words:**

> Owner decision: approve needs_louis item stabilise-read-block as recommended. Expose StreamDecoder::read_block as a Drop-recycling BlockGuard. Record the decision in the claim, clear needs_louis, and take the work through the normal gates.

- **Decision:** the recommended option of the claim's question. `StreamDecoder` gains a public, documented way to borrow each decoded block without copying it, as a guard that returns the block's buffer to the decoder's bounded pool when dropped. Raw `read_block(spent)` is not un-hidden. Naming and the exact signature are delegated design, recorded on the claim.
- **Applies:** the `stabilise-read-block` claim only; RULES D (public API). Its frozen `stop_test` (zero `unsafe`, exact bytes on the unit, plateau and unwind tests, no regression on `BzReader` and `StreamDecoder::read`, verified recycling bounded by `slots`), CI and review gates are unchanged.

## 2026-12-19: settle the general dispatch's 4- and 6-core x4 gap on identical input before merging #3714

- **Source:** Louis, in his own Claude Code session on 19 December 2026, answering the `cpu-identity-free-dispatch` claim's `needs_louis` (#3746).
- **Observed:** 2026-12-19, about 16:00 UTC.
- **Owner's words:**

> Owner direction: settle the 4- and 6-core gap in the CPU-identity-free dispatch readback (#3746) before merging #3714.
>
> The readback supports enabling the whole-output fast path at 8 cores (Wikidata x4 at 16 threads, 5.2% less wall time), with no 10-core regression. But three 4- and 6-core x4 comparisons against master were 2.4-4.1% slower, although both builds chose the same decoder route. The suspected cause is a harness difference: one arm joins input files inside the timed region while the other reads a single prepared file.
>
> 1. Confirm from the recipe code that the arms handle input differently, and where the timer starts in each.
> 2. Run a short i9 check (about 30 minutes, standing queue authorisation): both arms read the same single prepared x4 file, with any joining done before timing, at 4, 6, 8 and 10 cores, default and jcc32 builds, interleaved pairs. Freeze the rule first: merge if no cell regresses beyond its paired interval and the 8-core gain holds.
> 3. If the gap disappears, record the harness fault in the readback, fix the recipe so future runs can't repeat it, and integrate #3714 under the gates. If it persists with identical input, find what differs at 4 and 6 cores despite the same route, and don't merge until that's explained.
>
> Don't restore the CPU-name check in either case. Commits as Louis Maddox <louismmx@gmail.com>, no AI attribution.

- **Decision:** neither option of the `needs_louis` as written: #3714 merges only on the frozen verdict of a new i9 check, `bench-general-dispatch-x4-i9` (registration `research/composition-probes/general-dispatch-x4-i9/README.md`), in which every arm reads one prepared x4 file. MERGE needs no cell of either build with its lower bound above 1.00, and 16 threads on 8 cores with its upper bound below 1.00 in both builds. On HOLD, #3714 waits until the 4- and 6-core difference is explained. The run is queued under the standing authorisation.
- **Applies:** the `cpu-identity-free-dispatch` claim and #3714 only. Its other gates (independent review of the rule-1 constant `DIRECT_FROM_CORES` 8 and of the new registration, exact-head CI, B5 if `unsafe` changes) are unchanged. The CPU-name check is not restored on either verdict.

## 2026-12-19: a merged workstation queue row is its own run request

- **Source:** Louis, in his own Claude Code session on 19 December 2026 (claim `queue-row-signal`).
- **Observed:** 2026-12-19, about 18:15 UTC.
- **Owner's words:**

> Owner direction: close the gap between a merged workstation queue row and its ready tag, so queued tests never wait on a manual signal again.
>
> Today bench/run_requests.py (run every 15 minutes by .github/workflows/run-signal.yml) turns explicit run-request refs into ready/<recipe> tags under strict gates, but merging a queue row creates no request: queue_rows.py --before-signal only reports eligibility. On 19 December the V6b row (#3752) merged at 17:49 and sat unsignalled while two manual dispatches signalled a different recipe.
>
> 1. Row as request: extend the reconciler so that each row in master's bench/workstation-queue.txt that carries a pin (pin=<sha>), a claim, a PR and a review ID is treated as a run request, with exactly the existing gates:
>    - the pin is on the row's branch;
>    - PR head and review are at the pin, with no changes requested;
>    - green CI as CLAUDE.md defines it;
>    - a live claim hold;
>    - no hold/<recipe>;
>    - no existing run-receipt/<recipe>/<pin>.
>    Use the same atomic, leased activation and receipt tombstone. Explicit requests and manual dispatch keep working. Where a row lacks a field the reconciler needs, make queue_rows.py require it when the row is written.
> 2. Watchdog: when a row has been on master for more than 20 minutes without ready/<recipe>, have the reconciler record which gate is failing and for which recipe. Surface it in frontier.py brief as a blocker naming the recipe, the gate and the fix.
> 3. Trigger the reconciler on pushes to master that touch bench/workstation-queue.txt, so rows are picked up within minutes rather than at the next 15-minute sweep.
> 4. Test: two eligible rows merged with no manual signal must each get exactly one ready tag at their pins. A row with a failing gate must get no tag, and must show in brief with the right gate.
>
> Keep the security model: rows are master-trusted data, never executed. This is a change to signal and gate code, so get independent scrutiny before merging. Commits as Louis Maddox <louismmx@gmail.com>, no AI attribution.

- **Decision:** a pinned row on master (`pin=`, `claim=`, `pr=`, `review=` columns, or one of the two exact older description shapes) is a run request decided by the request gates; every gate the request path already had beyond the six listed is kept unchanged (claim card open or review without needing Louis; open flags; a workstation queue claim naming the recipe, or an investigation whose registered plan at the pin fits its budget; release-reference pins), after the independent review (6425657977) found the first draft had dropped the claim-to-recipe gates; one gate is added for rows (no attempt of the recipe at the pin on the evidence branch), and a cleared receipt at the pin is reported, not re-signalled. A row never moves a ready tag at another commit. The watchdog's record lives on `refs/heads/queue-watch`.
- **Applies:** `bench/run_requests.py`, `run-signal.yml`, `queue_rows.py` and the brief; the 9 November standing authorisation is unchanged (a row is signalled only when it is frozen, reviewed and green), no gate is relaxed, and manual dispatch and explicit requests are unchanged.

## 2026-12-19: ordered integration (#3714, V6b, par_fused) and 1–4T breadth follow-up

- **Source:** Louis, in his direct session on 19 December 2026, answering `v6-in-context`'s `needs_louis` and directing ordered integration.
- **Observed:** 2026-12-19, about 22:25 UTC (amendment about 22:45 UTC after `bench-par-fused-breadth-i9` landed).
- **Owner's words:**

> Owner direction: integrate in order.
> 1. PR #3714 (cpu-identity-free-dispatch). Independent review 6426472048 found MERGE at 7441827e, but the head is now a12b440a. Check what changed since the review. Re-review if the change is substantive, otherwise confirm the verdict still applies. Integrate with coord.py head-sha before and after, coordinating with the live hold's owner.
> 2. V6b: owner approves merging V6b, not V6 (needs_louis in frontier/claims/v6-in-context.toml), on condition of a B5 re-check of the node() delta (direct link-word stores replacing fill(0)). Do the B5 check independently, then integrate, rebased after #3714.
> 3. bench-par-fused-breadth-i9 started on the i9 at 22:16Z (PR #3769). When its evidence lands, verify the bundle and run score_breadth.py. On PROMOTE_ALL or PROMOTE_SCOPED, implement the production change after #3714 and V6b are in: par_fused becomes the default for the passing regimes, with fallbacks as PERFORMANCE-POLICY.md requires. Follow RULES.md, get independent review, and integrate. On HOLD, report which cells failed and why. Dequeue and retire its tag either way.
> 4. Put a release request in needs_louis with the composed before/after numbers, measured on the i9 if possible.
> Commits as Louis Maddox <louismmx@gmail.com>, no AI attribution.

- **Owner's amendment, verbatim:**

> Amendment: bench-par-fused-breadth-i9 returned PROMOTE_SCOPED(6c_6t, all_8t, all_10t), hard gates PASS (bundle par-fused-breadth-i9/run-20261219T221629Z). Promote par_fused for those regimes per step 3. Then investigate the only loss, all_4t on Wikidata (1.08x; 1.14x on x4) while 4c_4t wins (0.84x). Shipped stream runs 23% faster unpinned (220 vs 286 ms) and par_fused does not change (250 ms), which suggests the shipped path's helper threads use idle cores beyond the requested 4. Confirm this from the thread and CPU counters. Then either let par_fused use spare cores in the same way, or document why the comparison is not like for like. Register a frozen breadth re-run for 1-4 threads and queue it. Those regimes include 0.69x at 1T and 0.62x at 2T on Wikidata, which the current scope leaves out.

- **Decision:** integrate strictly in sequence: (1) PR #3714 (`cpu-identity-free-dispatch`), (2) V6b (not V6) after an independent B5 re-check of `node()`'s direct link-word stores, (3) `par_fused` as the production default for the passing `PROMOTE_SCOPED(6c_6t, all_8t, all_10t)` regimes with fallbacks per `PERFORMANCE-POLICY.md` plus dequeue and tag retirement of `bench-par-fused-breadth-i9`, (4) root-cause confirmation of `all_4t` from thread and CPU counters plus a frozen, queued 1–4T breadth re-run, and (5) a `release-0-5-34` request in `needs_louis` with composed before/after numbers. `frontier/dead-ends.tsv` stays append-only (V6's STOP row remains as historical record; V6b supersedes it via `v6-in-context`).
- **Applies:** PR #3714, V6b (`v6-in-context`), `par_fused` scoped promotion, `bench-par-fused-lowt-i9`, and `release-0-5-34`; RULES A4, B5, C5, D, E2 and `PERFORMANCE-POLICY.md` remain unchanged.


## 2026-12-20: 0.5.34 publishes on a passing preflight and paired per-API run; the version and the API story are made honest

- **Source:** Louis, in his direct session on 20 December 2026, answering `release-0-5-34`'s `needs_louis`.
- **Observed:** 2026-12-20, about 13:20 UTC.
- **Owner's words, verbatim:**

> Owner direction: ship 0.5.34 and make the API story honest.
> 1. Release 0.5.34 (claim release-0-5-34, candidate_pin 7adb4a0d vs v0.5.33). The standard preflight times only the streaming decoder (bench/release_preflight.py), so in addition run a paired i9 comparison of candidate vs 0.5.33 on decode_parallel (Wikidata x1 and x4, 10T), the in-memory reader, the streaming reader, and an end-to-end "decode a file and write it to a file" run, with breadth corpora under the policy's guardrails. Queue behind the running bench-retained-rank-breadth-i9; do not disturb it. If the preflight and the paired run pass, publish per docs/RELEASING.md: the owner approves publication on that condition (record verbatim in docs/journal/decisions.md and clear needs_louis). Release notes report each API's before/after separately and state plainly which gained what. If any gate fails, do not publish; report which and why.
> 2. Version: if 0.5.34 adds any public API, list it and put the choice between 0.5.34 and 0.6.0 in needs_louis, with the Cargo 0.x semver consequence stated. Otherwise publish 0.5.34.
> 3. Library docs: add a "Which API should I use?" page (streaming reader, in-memory reader, decode_parallel, lent buffers) with a plain recommendation per use case and the i9 numbers for each. Remove "experimental" from anything shipping as a default, and say why for anything that stays experimental.
> 4. Then: the fresh-buffer transfer test (a paired 10T x4 decode_parallel run toggling only the long-word writer flag), and the distinct-block corpus from the wikidata-pq cutter (lmmx/wikidata-pq#241) pinned in bench-data, alongside x4.
> Commits as Louis Maddox <louismmx@gmail.com>, no AI attribution.

- **Decision:** the release request in `release-0-5-34`'s `needs_louis` is answered: publication of 0.5.34 from `candidate_pin` 7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b is approved on condition that (a) every RELEASING.md §3 gate passes, including the mandatory §3.5 `bench-release-preflight` against v0.5.33, and (b) an additional frozen, paired i9 comparison of the candidate against v0.5.33 passes on each public decode API separately (whole-output `decode_parallel` on Wikidata x1 and x4 at 10 threads, `BzReader::parallel_in_memory`, the streaming `BzReader::parallel`, and an end-to-end file-to-file decode), with breadth corpora judged under PERFORMANCE-POLICY.md's guardrails. The paired run queues behind `bench-retained-rank-breadth-i9` and never interrupts it. Any failed gate holds publication and is reported. The old `needs_louis` is cleared. 0.5.34 adds public API (listed on `release-0-5-34-version`), so under point 2 the patch-or-minor choice (0.5.34 or 0.6.0) is a new owner decision in that card's `needs_louis`; release preparation and both physical gates proceed meanwhile, and only Deploy Release's `bump` waits on it.
- **Applies:** `release-0-5-34`, `release-0-5-34-version`, RELEASING.md §§3–6; RULES A4, C5, D, E2 and PERFORMANCE-POLICY.md unchanged.

## 2026-12-20: shared per-block cost model, Wikidata objective with breadth guardrails, intrinsic routing, counter-backed mechanism claims, and overlap-corrected forecasts

- **Source:** Louis, in direct session on 20 December 2026 (RULES A4, D).
- **Observed:** 2026-12-20, about 13:20 UTC.
- **Owner's words, verbatim:**

> - One model, not one per corpus. Prices are machine properties shared across all data; counts and routing are computed per block. The model routes every block exactly as the decoder does (the Open admission rule is deterministic) and prices whichever path it takes, with counts and prices for both the Open and non-Open paths, on Wikidata and the breadth corpora.
> - Validate the model on each corpus separately. Where it misses, find the missing term (often a price that depends on a block statistic such as run-length distribution) rather than fitting separate prices. A per-corpus correction factor is allowed only as recorded debt, with the gap named for later explanation.
> - The objective is Wikidata wall time. The other corpora are guardrails: no regression beyond PERFORMANCE-POLICY tolerance. They are constraints, not equal-weight objectives.
> - Use the model asymmetrically: paper may kill a candidate only on the Wikidata objective, where it is calibrated against the i9. On guardrail corpora the model only flags a risk, which the i9 breadth run decides. Never kill a viable idea on an uncalibrated guardrail prediction.
> - When a change helps one class of block and hurts another, route per block on an intrinsic property known before the costly work. Never route by recognising a corpus or file.
> - Every mechanism claim (cache residency, misses, mispredicts) comes with a counter prediction checked alongside the timing. A time gain whose stated mechanism is absent from the counters is unexplained, not confirmed.
> - Composed forecasts carry the overlap correction now in research/cost-map/plan.py (#3799), recalibrated as new composed readbacks land.

- **Step 4 amendment, verbatim:**

> Minor amendment — On step 4: don't add a blanket ignore rule for research Cargo.lock files. Fix the split-flatq recipe at the source: build in scratch, or, if its lockfile is meant to be pinned, commit a current one and build with --locked. Add a narrowly scoped ignore rule only for a generated, untracked file. Make the runner check that git status is identical before and after every recipe.

- **Decision:** Standing policy in force prospectively. One shared machine-price cost model routes every block deterministically like the decoder and prices both Open and non-Open paths; validation runs per corpus, missing terms are fixed physically (per-corpus correction factors only as recorded debt with the gap named), paper kills happen only on calibrated Wikidata wall time while guardrails flag risks for i9 breadth runs, block-class trade-offs route on intrinsic pre-cost properties (never corpus/file recognition), mechanism claims carry counter predictions checked alongside timing, and composed forecasts carry the overlap correction in `research/cost-map/plan.py` (#3799).
- **Applies:** `frontier/CAPABILITIES.md`, `docs/team/PERFORMANCE-POLICY.md`, `research/cost-map/`, `research/whole-span/i9/`, and the workstation runner (`bench/await-submit.sh`, `bench/run-queue.sh`). Existing frozen verdicts (`#3800` FlatQ STOP included), §1 hard gates, B5 safety rules, and C5/C6 evidence requirements remain unchanged.

## 2026-12-20: machine-code confirmation for paired kernel and binary comparisons

- **Source:** Louis, in direct session on 20 December 2026 (RULES A4, D).
- **Observed:** 2026-12-20, about 17:46 UTC.
- **Owner's words, verbatim:**

> Every paired kernel or binary comparison confirms from the machine code that both arms were compiled with the same target features and that the hot loop is the intended one, before any result is reported. (The hill-climb session's K1 "-24.5%" was a baseline missing `#[target_feature(enable = "avx2")]`.)

- **Decision:** Standing rule in force prospectively. Before reporting any paired kernel or binary comparison result, confirm from the compiled machine code (e.g., `objdump -d` / disassembly check archived with the run bundle) that both arms were compiled with the same target features and that the hot loop is the intended one.
- **Applies:** `docs/team/PERFORMANCE-POLICY.md` (§1, §4, §5) and all paired kernel/binary benchmark harnesses and recipes.

## 2026-12-20: the 0.5.34 release is a patch bump

- **Source:** Louis, in direct session on 20 December 2026, answering `release-0-5-34-version`'s `needs_louis`.
- **Observed:** 2026-12-20, about 15:10 UTC; repeated unchanged about 18:08 UTC.
- **Owner's words, verbatim:**

> Owner decision on release-0-5-34-version: 0.5.34 (bump=patch). Record it verbatim in docs/journal/decisions.md and close the card.

- **Decision:** the release at `candidate_pin` 7adb4a0d810f407674c9b5cb5ccd07fdbce9d57b is versioned 0.5.34: Deploy Release runs with `bump=patch`. Its additive public API (`BlockGuard` and `StreamDecoder::next_block`, `Kernels::neon()`/`pmull()`, the new Cargo features) ships under 0.5, so every `mibz2 = "0.5"` dependent receives it on `cargo update`. `release-0-5-34-version` is done. Publication itself remains conditional on the 20 December release approval (the §3.5 preflight and the paired per-API run both passing).
- **Applies:** `release-0-5-34-version` (closed), `release-0-5-34` (Deploy Release `bump`); RULES A4, C5, D, E2 unchanged.

## 2026-12-20: bench-retained-rank-stack-i9 accepted as KEEP and 1.5% secondary-corpus delegated envelope

- **Source:** Louis, in direct session on 20 December 2026 (RULES A4, D).
- **Observed:** 2026-12-20, about 18:32 UTC.
- **Owner's words, verbatim:**

> Owner decision: bench-retained-rank-stack-i9 (HOLD) is accepted. The text 1T +1.3% loss is an acceptable trade for Wikidata x1 1T -2.1% (both builds) and x4 10T -3.9% (jcc32), with the mechanism confirmed. Record this verbatim in docs/journal/decisions.md and treat the run as KEEP for retained-ranks.
> Standing change, record it and fold it into docs/team/PERFORMANCE-POLICY.md section 2: a secondary-corpus loss of at most 1.5% beyond noise is within the delegated envelope when at least one Wikidata cell gains beyond noise in the primary build and no Wikidata cell regresses beyond noise. Larger secondary losses still come to the owner.

- **Decision:** The frozen `HOLD` verdict in `origin/evidence` (`retained-rank-stack-i9/run-20261220T181942Z.tar.gz`, commit `0e37ef95351b32c1a1d02ef678f43a86c474f95c`, SHA-256 `5c729733a0a644e6ccb0d1053bb9b433672eda8bc590a5d19ff0571007fee31e`, pin `90c711f875f14a39f96aa0f709f6cbe6b8cb3410`) stays intact and append-only; by owner decision, the run is treated as `KEEP` for `retained-ranks`. A targeted default-build Wikidata x4 10T rerun (`bench-retained-rank-stack-x4-default-i9`) is queued to tighten its interval (`1.0097`, CI `0.963–1.058`). Prospectively, a secondary-corpus (or non-Wikidata `text`) wall loss of at most 1.5% beyond noise is within the delegated envelope when at least one Wikidata cell gains beyond noise in the primary build and no Wikidata cell regresses beyond noise; larger secondary losses still come to the owner.
- **Applies:** `docs/team/PERFORMANCE-POLICY.md` §2, `bench/primary_tradeoff.py`, `retained-rank-stack`, and future performance scoring. Existing frozen verdicts and §1 hard gates remain unchanged.

## 2026-12-20: the machine-code parity rule covers research comparisons, not release gates

- **Source:** Louis, in direct session on 20 December 2026 (RULES A4, D), on #3820.
- **Observed:** 2026-12-20, about 18:10 UTC.
- **Owner's words, verbatim:**

> On #3820: that rule was written for research kernels and hand-built comparison binaries, where one arm can silently lack a target feature. It does not apply to the release gates, which compare the published library versions built by the same harness with identical flags; a lost feature there would be a real regression the timing catches. Don't build the parity check for this release. Note the scope in the per-API registration in one line, and amend #3820's wording in the item-4 PR to say it covers research comparisons, not release gates. Priority is merging #3808 and signalling the i9.

- **Decision:** the 20 December machine-code parity rule (PERFORMANCE-POLICY §1, §4, §5) applies to paired research comparisons: research kernels and hand-built comparison binaries. Release gates (the §3.5 preflight, the §5c sweep, owner-directed per-API release comparisons) are outside it. The 0.5.34 per-API registration records this in one line.
- **Applies:** `docs/team/PERFORMANCE-POLICY.md` (§1, §4, §5 wording), `docs/journal/2026-12-20-release-0534-apis-registration.md`.

## 2026-12-20: 0.5.34 publishes with the per-API gate's two trade-offs accepted

- **Source:** Louis, in direct session on 20 December 2026 (RULES A4, D), on the `bench-release-0534-apis` FAIL.
- **Observed:** 2026-12-20, about 22:15 UTC.
- **Owner's words, verbatim:**

> Owner decision on the bench-release-0534-apis FAIL: accept both trade-offs. The in-memory lent reader's text 10T +2.5% and the file-to-file in-memory path's +10.5 MiB peak RSS on pattern are accepted for this release. Record this verbatim in docs/journal/decisions.md. If the streaming preflight passes, publish 0.5.34. Release notes must report each API's measured before/after from this run, including that Wikidata x4 gains are small (in-memory reader 148.4 -> 148.1 ms; decode_parallel 267.3 -> 265.2 ms) and that the larger in-memory gain is at Wikidata x1 (-8.5%), and name both accepted trade-offs.

- **Decision:** the frozen FAIL stands as recorded (`release-0534-apis/run-20261220T205027Z`). Two trade-offs are accepted for 0.5.34 only:
  - `BzReader::parallel_in_memory` read through `fill_buf` (lent) is 2.5% slower on text at 10 threads, 1.0250 [1.0025, 1.0480];
  - file-to-file decoding through the in-memory reader has peak RSS 10.5 MiB (11.5%) higher on pattern at 10 threads, which the gate left to the integrating author's weighing (PERFORMANCE-POLICY §2 rule 4).

  Publication of 0.5.34 (`bump=patch`, candidate `7adb4a0d`) is approved on the §3.5 streaming preflight passing. The release notes report each API's before and after from this run, state that the Wikidata x4 gains are small and the larger in-memory gain is at Wikidata x1, and name both accepted trade-offs.
- **Applies:** `release-0-5-34` (publication condition), the 0.5.34 CHANGELOG and release notes; no standing change to PERFORMANCE-POLICY.


## 2026-12-21: a cooperative batch may run past batch_seconds when nothing else is waiting

- **Source:** Louis, in his own words:

  > Owner sign-off for a change to bench/run-queue.sh and the cooperative batch runner: a batch may run past its batch_seconds allowance when no other recipe has a ready tag waiting, and its evidence then counts as complete rather than partial. The allowance still applies whenever another ready recipe is waiting. Record the rule in frontier/OPERATIONS.md, test both cases, and land it as a PR.

- **Why:** `bench-retained-rank-breadth-i9` overran its 15-minute allowance (28m40s against 15 minutes) and produced no score. The allowance exists to keep the machine free for waiting work; with none waiting, an overrun costs no one.
- **Applies:** `bench/cooperative.py` and `bench/run-queue.sh` (the waiting probe), from the commit that carries them. "Waiting" means a ready tag with no hold at an unattempted pin, or another attempt's pending turn; an unknown answer counts as waiting. `budget_seconds` is unchanged. The rule is in `frontier/OPERATIONS.md`, "A batch past its allowance with nothing waiting".

## 2026-12-23: `decode_parallel_into` goes to production acceptance on all supported systems

- **Source:** Louis, in direct session on 23 December 2026 (RULES A4, D), answering `whole-output-provisioning`'s `needs_louis`.
- **Observed:** 2026-12-23, about 09:20 UTC.
- **Owner's words, verbatim:**

> Owner decision: take decode_parallel_into and OutputBuffer forward to production acceptance on all supported systems, not Linux only. Independently review the fallback fix at the new head, then register and run a short i9 confirmation of the failed fallback cells and relevant regression guards. Preserve the registered rules and the existing decode_parallel contract.
> You may create a temporary, isolated memory-limited cgroup in the cloud container for the hard physical-memory test, provided the environment permits it. Compare the prototype and v0.5.35 under the same limits, with valid and malformed inputs, and clean up only the cgroup and test processes you created. Do not bypass any environment restriction.
> Also compare the new API against the existing library composition of the in-memory reader plus read_to_end into a cleared, reused Vec, with identical contiguous output and matched first/repeat/growing-file costs. This is a research comparison, not a new acceptance threshold.
> Document the measured RAM retention, explicit release cost and error contract. Keep macOS/Windows performance unverified until tested natively. If all acceptance and safety gates pass, bring the final API design and version recommendation back to me; do not merge or release it yet. Commits as Louis Maddox <louismmx@gmail.com>, no AI attribution.

- **Decision:** #3899 proceeds to acceptance: independent B5 review at its new head, then `bench-decode-into-r5-i9`. Neither merge nor release follows from a pass; the API design and version recommendation return to the owner.
- **Applies:** `whole-output-provisioning` arm (c), `decode-into-r5-i9-queue`, #3899.

## 2026-12-24: `decode_parallel_into` (#3899) is parked, and is not part of 0.5.36

- **Source:** Louis, in direct session on 24 December 2026 (RULES A4, D), answering `whole-output-provisioning`'s `needs_louis`: may `decode_parallel_into` and `OutputBuffer` be merged on all supported systems and shipped as 0.5.36?
- **Observed:** 2026-12-24, about 06:35 UTC.
- **Owner's words, verbatim (the part that decides this):**

> #3899 is parked, not approved for integration and not part of 0.5.36. Record that as the owner decision through the normal claim procedure.

- **Decision:** #3899 does not merge, and 0.5.36 ships without it. The 23 December direction to take it to production acceptance has run its course: its i9 confirmation is read back (#3946), and the merge and release it reserved to the owner are not approved. The measurements and reviews stand as recorded. No reason or reopening date was given; only a new owner decision reopens it.
- **Applies:** `whole-output-provisioning` (now `blocked`, with its question to the owner cleared), #3899. `release-0-5-36` already excludes it, so its scope does not change.

## 2026-12-24: 0.5.36 is requalified with #3628; no waiver and no repeat of the failed candidate

- **Source:** Louis, in direct session on 24 December 2026 (RULES D), after the section 3.5 preflight of candidate `06f2cce2` returned VALID FAIL on Wikidata at 8 threads, 1.0182 [1.0078, 1.0287] (`frontier/deltas/2026-12-24-release-0536-preflight-fail.md`).
- **Observed:** 2026-12-24, 07:17 UTC.
- **Owner's words, verbatim:**

> Yes: proceed with #3628 integration under its existing reviewed exact-head gates, and qualify a new 0.5.36 candidate including both #3910 and #3628. Keep the original VALID FAIL and binary-layout evidence intact; no waiver or repeat of the unchanged candidate. The release holder should perform the required sweep and final preflight against v0.5.35. If the combined candidate still fails, investigate the mechanism rather than cycling builds until one passes. Publish only after the normal release gates pass. Use durable repository state, not inter-session coordination messages.

- **Decision:** (1) #3628 merges once its gates pass at its reviewed head. (2) Candidate `06f2cce2` is retired with its verdict; it is neither waived nor measured again. (3) The holder of `release-0-5-36` pins a master commit holding both #3910 and #3628, and runs the section 5c sweep and the section 3.5 preflight against v0.5.35 on it. (4) A further failure starts an investigation of the mechanism, not another candidate built to pass. (5) Publication follows only a pass of every ordinary gate.
- **Applies:** `release-0-5-36`, `contiguous-large-output`, #3628. This replaces the statements in #3628 and its records that the change goes to the release after 0.5.36.

## 2026-12-24: English Wikipedia articles are a secondary target; Open's cap is not widened

- **Source:** Louis, in the project chat on 24 December 2026 (RULES A4, D), answering whether English Wikipedia articles should count as a target after #3973 found the fallback route is 99% of their block time.
- **Observed:** 2026-12-24, 08:10 UTC.
- **Owner's words, verbatim:**

> Yes, use English Wikipedia articles as a secondary performance target for the fallback-heavy route, with representative pinned windows and explicit separate measurements. Wikidata ×4 fresh decode_parallel remains the primary 10 GB/s objective; do not weaken its guardrails or conflate the two. Preserve the all-256-byte vectorised front candidate and pursue validation if the binary gain transfers end to end with no Wikidata or breadth regression. Don't spend release-critical i9 time on it before the existing candidates. No cap widening on the evidence from #3973. Work under the existing acceptance rules and keep the current STOPs closed.

- **Decision:** (1) English Wikipedia articles are a secondary target, measured on pinned windows and reported apart from Wikidata. The acceptance rules do not change: a gain there is not a primary gain. (2) The front for blocks that use all 256 byte values is kept, and validated if its gain on binaries holds end to end with no Wikidata or breadth loss; its i9 time comes after the existing candidates. (3) Open's 0.27 n cap is not widened on #3973's evidence. (4) Existing STOPs stay closed.
- **Applies:** `PERFORMANCE-POLICY.md` section 2, `CAPABILITIES.md`, `open-build-once` (its cap arm), #3935 (its cap commit), `decoder-composition--enwiki-fallback-route`.

## 2026-12-24: #3992 may be promoted on binaries and source code, after an i9 comparison

- **Source:** Louis, in direct session on 24 December 2026 (RULES D), answering the independent reviewer's question: may #3992 become a default although PERFORMANCE-POLICY §2 rule 1 asks for a gain on Wikidata or `text`, and it shows none?
- **Observed:** 2026-12-24, 09:28 UTC.
- **Owner's words, verbatim:**

> Accept binaries and source code as secondary performance targets for #3992. No Wikidata or text speedup is required, but retain their non-regression guards. Finish independent B5 review and CI, then run a registered end-to-end i9 comparison after 0.5.36's release work. If the measured gain survives and the guards pass, promote it by default. Keep Wikidata ×4 as the primary objective; no general waiver of acceptance safeguards.

- **Decision:** (1) For #3992 alone, a gain on binaries and source code stands in for rule 1's primary gain. (2) #3992 changes the default route, so its merge is the promotion and waits for the i9 comparison. (3) That comparison is registered and queued behind 0.5.36's i9 work. (4) No Wikidata or `text` cell may lose beyond noise: rule 2's allowances need a Wikidata gain, which #3992 does not claim. (5) The rule is unchanged for every other change.
- **Applies:** #3992, `wide-symbol-front`, `wide-symbol-front-i9` (`research/composition-probes/wide-symbol-front-i9/README.md`).

## 2026-12-24: the `pattern` 4-thread CI flag on #4028 is accepted, for that change alone

- **Source:** Louis, in the project chat on 24 December 2026 (RULES A4, D), answering whether #4028 may merge with a secondary loss that PERFORMANCE-POLICY section 2 rule 3 does not accept.
- **Observed:** 2026-12-24, 20:03 UTC.
- **Owner's words, verbatim:**

> I accept the specific pattern 4-thread CI regression flag on #4028 (head 27a44b8a32adac1881b159465e570ac15a088782), given the independent review and substantial measured 2–3-thread streaming gains. Record my decision in the journal, retain the actual flagged result, merge under the remaining normal gates, and proceed with the focused 0.5.37 release. No general policy exception or rerun to erase the flag.

- **The flagged result, which stands:** CI's paired bench at `27a44b8a` against `8b618a6e` (run 51644690419, 10 rounds, AMD EPYC 7763) reads `pattern` at 4 threads +5.1% (+0.6%, +9.8%) wall, about 1 ms, with CPU −0.8% (−5.8%, +4.6%) and peak memory +5.2%. Neither Wikidata nor `text` gains at 4 threads.
- **What it was weighed against:** the i9 readback, Wikidata x1 wall 0.582 and 0.525 of 0.5.36 at 2 and 3 threads (`frontier/deltas/2026-12-24-low-thread-worker-only-i9-readback.md`), and the independent reading in review 6500110540 of #4028, which finds that no decoding code changed at 4 threads and recommends accepting.
- **Decision:** (1) #4028 merges with this one flag accepted, once its other gates pass; it merged as `fbc95900`. (2) The flag is neither rescored nor measured again to remove it. (3) Rule 3 is unchanged for every other change, including later flags on this cell. (4) A focused 0.5.37 release follows.
- **Applies:** #4028, `low-thread-open-unification`, the 0.5.37 release.

## 2026-12-25: the `pattern` 4-thread CI flag on #4025 is accepted, for that change alone

- **Source:** Louis, in the project chat on 25 December 2026 (RULES A4, D), answering whether #4025 may merge with a secondary loss that PERFORMANCE-POLICY section 2 rule 3 does not accept.
- **Observed:** 2026-12-25, 13:35 UTC.
- **Owner's words, verbatim:**

> I accept the specific CI pattern regression at four threads for #4025 at head 83eb821b (+5.4%, 95% interval +1.3% to +9.7%, about 1 ms), given the verified Wikidata gains and CLEARED text recheck. Record this decision without changing the general performance policy. Proceed with independent integration review and the focused 0.5.38 release once its normal qualification gates pass.

- **The flagged result, which stands:** CI's paired bench at `83eb821b` against `f97f3b68` (run 51764056432, 10 rounds, Xeon 6975P-C) reads `pattern` at 4 threads +5.4% (+1.3%, +9.7%) wall, about 1 ms, with CPU −1.0% (−4.3%, +2.5%) and peak memory +5.0%. Neither Wikidata nor `text` gains at 4 threads there. Three earlier heads read that cell +0.1%, +0.7% and +0.8%. The i9 runs did not include `pattern`.
- **What it was weighed against:** on the i9, Wikidata x4 wall 0.926 to 0.958 of master from 8 to 20 threads, and the re-run of `text` at 2 threads, 1.0015 [0.9878, 1.0155] (`frontier/deltas/2026-12-25-scanner-input-window-i9-readback.md`, `frontier/deltas/2026-12-25-scanner-input-window-text-i9-readback.md`).
- **Decision:** (1) #4025 may merge with this one flag accepted, once it has an independent integration review and its other gates pass. (2) Rule 3 is unchanged for every other change, including later flags on this cell. (3) A focused 0.5.38 release follows, under its normal gates.
- **Applies:** #4025, `scanner-adaptive-seam-composed`, the 0.5.38 release.

## 2026-12-25: one recheck of `text` at 8 threads for 0.5.38, published only if it clears

- **Source:** Louis, in the 0.5.38 release thread on 25 December 2026 (RULES A4, D), choosing an option on a decision card. The words below are the card's, which he chose; he did not type them.
- **Observed:** 2026-12-25, 19:26 UTC.
- **The question and the chosen option, verbatim:**

> Allow one i9 recheck of text at 8 threads for 0.5.38?
>
> Recheck once, publish if it clears: Text at 8 threads runs about 640 rounds under a rule fixed first; 0.5.38 publishes only if it clears, otherwise it stays held.

- **The failed result, which stands:** the i9 pre-release gate of `1167b7d6` against v0.5.37 read `text` at 8 threads 1.0310 [1.0010, 1.0619] over 12 rounds, about 0.6 ms, with Wikidata at 0.936 to 0.964 from 8 to 20 threads (`frontier/deltas/2026-12-25-release-0538-preflight-fail.md`).
- **Not chosen:** accepting the loss without a recheck, and holding to investigate.
- **Decision:** (1) `bench-release-0538-text-8t-i9` runs once, under the rule frozen in `research/composition-probes/release-0538-text-8t/README.md`. (2) If it reads CLEARED, 0.5.38 is published at that candidate, and its notes report both runs. (3) If it reads anything else, 0.5.38 stays held. (4) PERFORMANCE-POLICY and the release gate are unchanged for every other candidate. This entry carries no waiver line: one is added only after a CLEARED result.
- **Applies:** `release-0-5-38`, candidate `1167b7d6` against v0.5.37.

## 2026-12-25: 0.5.38 is published past its recorded preflight failure, because the recheck cleared

- **Source:** Louis, in the 0.5.38 release thread on 25 December 2026 (RULES A4, D): his choice on the decision card in the entry above. Its condition was met by the run below. The words are the card's, which he chose; he did not type them.
- **Observed:** 2026-12-25, 19:26 UTC (the choice); 20:36 UTC (the run that met its condition).
- **The question and the chosen option, verbatim:**

> Allow one i9 recheck of text at 8 threads for 0.5.38?
>
> Recheck once, publish if it clears: Text at 8 threads runs about 640 rounds under a rule fixed first; 0.5.38 publishes only if it clears, otherwise it stays held.

- **The condition:** `bench-release-0538-text-8t-i9` read **CLEARED**: `text` at 8 threads 0.9975 [0.9942, 1.0007] over 640 paired rounds (`frontier/deltas/2026-12-25-release-0538-text-8t-cleared.md`).
- **What stands:** the preflight's VALID FAIL on that cell, 1.0310 [1.0010, 1.0619] over 12 rounds, stays as recorded. The recheck does not turn it into a pass. The preflight is still the release gate; publication rests on this RELEASING §3.5 exception, not on the recheck's plan.

release-preflight-waiver: 1167b7d6c46f031a12facd7c44b9ec3266155620 726072171020517853f96e9714f7ac6af80faf56

- **Applies:** 0.5.38 only, for that candidate against that base and that one cell. PERFORMANCE-POLICY and the gate are unchanged.

## 2026-12-30: 0.5.41 ships without the worker retune its sweep adopted

- **Source:** Louis, in the project chat on 30 December 2026 (RULES A4, D), in answer to the question on `release-0-5-41`'s claim card.
- **Observed:** 2026-12-30, 09:29 UTC.
- **The words, verbatim:**

> Ship 0.5.41 with the qualified front-only Z change alone. I approve the specific §3.4 exception to defer the 6-thread 4/16 retune, given the pooled text regression. Keep the existing 5/20 setting, record this decision, and proceed directly through the registered preflight and normal publication gates. Preserve the sweep evidence for separate qualification.

- **The rule excepted:** RELEASING §3.4 ships an adopted worker retune in the same release. The §5c sweep at `61e7ae9c` adopted lazy 4/16 over 5/20 at 6 threads pinned one a core (`frontier/deltas/2026-12-30-release-0541-sweep-adopts.md`). That verdict stands as recorded.
- **Decision:** `TRIMMED_AT_SIX` stays 5 in 0.5.41. The retune is a separate claim, `pinned6-lazy-4-16-retune`. The §3.5 preflight and every publication gate are unchanged, and this entry waives none of them.
- **Applies:** 0.5.41 only, candidate `4e16f514` against v0.5.40, and that one cell.

## 2026-12-30: one precision recheck of Wikidata at 2 threads for 0.5.41, published only if it clears

- **Source:** Louis, in the project chat on 30 December 2026 (RULES A4, D), in answer to the question on `release-0-5-41`'s claim card.
- **Observed:** 2026-12-30, 10:22 UTC.
- **The words, verbatim:**

> I authorise one independently reviewed, prospectively registered precision recheck of the failing 2T Wikidata streaming cell only, using the approximately 640 paired rounds proposed in #4177. Keep the actual VALID FAIL and its receipt intact. Freeze the decision rule before collecting data, retain the exact candidate and base, and balance run order. Publish 0.5.41 only if the recheck clears the ordinary policy. No waiver, full preflight rerun or further retries.

- **The failed result, which stands:** the i9 pre-release gate of `4e16f514` against v0.5.40 read the streaming reader on Wikidata at 2 threads 1.0214 [1.0027, 1.0404] over 12 rounds (`frontier/deltas/2026-12-30-release-0541-preflight-fail.md`).
- **Decision:** (1) `bench-release-0541-wikidata-2t-i9` runs once, under the rule frozen in #4178. (2) If it reads CLEARED, 0.5.41 may be published at that candidate and its notes report both runs. (3) If it reads anything else, 0.5.41 stays held. (4) There is no third run of the cell and no second preflight. This entry carries no waiver line.
- **Applies:** `release-0-5-41`, candidate `4e16f514` against v0.5.40. PERFORMANCE-POLICY and the release gate are unchanged.

## 2026-12-30: the release gate reads a cleared, registered recheck; no waiver for 0.5.41

- **Source:** Louis, in the project thread on 30 December 2026 (RULES A4, D), in answer to the question how to publish 0.5.41 if its recheck clears. He chose "Teach the tool to accept a recheck" over adding a waiver line and over not publishing.
- **Observed:** 2026-12-30, 12:32 UTC. The recheck itself was authorised at 10:22 UTC, in the entry above. Its words, verbatim:

> I authorise one independently reviewed, prospectively registered precision recheck of the failing 2T Wikidata streaming cell only, using the approximately 640 paired rounds proposed in #4177. Keep the actual VALID FAIL and its receipt intact. Freeze the decision rule before collecting data, retain the exact candidate and base, and balance run order. Publish 0.5.41 only if the recheck clears the ordinary policy. No waiver, full preflight rerun or further retries.

- **The option he chose, verbatim:** "I change the release check to read a cleared, registered recheck, with its own independent review and CI. Publishing waits for that."
- **Decision:** RELEASING §3.5 and `bench/release_preflight.py` accept one owner-authorised, registered recheck of a VALID FAIL's single failed primary cell, re-judged from its archive. The failed verdict stays, and no gate is waived.
- **The recheck authorised:** `release-preflight-recheck: 4e16f51447db5de00dfe1b5d7a854b1b9794f120 432979e7f2adf298bd5d4d08e7899fe8c97a7235 wikidata:2 bench-release-0541-wikidata-2t-i9`
- **Applies:** the mechanism to any later release, each time only on Louis's own authorisation of that recheck. The line to 0.5.41 only.
- **Later the same day:** the recheck read STANDS, so this gate refuses 0.5.41. Louis then published it by a separate exception, in the next entry. The mechanism here is unchanged.

## 2026-12-30: 0.5.41 ships with one confirmed streaming loss, by an exception for that release alone

- **Source:** Louis, in the project chat on 30 December 2026 (RULES A4, D), after the question on `release-0-5-41`'s claim card.
- **Observed:** 2026-12-30, 13:15 UTC.
- **The words, verbatim:**

> I explicitly authorise publishing mibz2 0.5.41 at the already qualified Z-only candidate 4e16f51447db5de00dfe1b5d7a854b1b9794f120, despite the one confirmed 2-thread Wikidata streaming regression. The 640-pair recheck reads 1.0036 [1.0011, 1.0061], STANDS: approximately 0.36% more time. This very small loss is an acceptable trade-off for the independently qualified approximately 7.1% reduction in fresh whole-output time on Wikidata ×4 (0.9287 [0.9258, 0.9316]), and comparable gains on ×1. Record this as an explicit owner-authorised exception bound to the exact candidate and base, referencing both the original VALID FAIL and the recheck receipt. Do not change their verdicts, loosen correctness or memory gates, rerun either benchmark, or silently generalise the exception to other releases. The earlier no-waiver instruction is superseded only for this specific measured trade-off. Complete the normal publication and release benchmark workflow for 0.5.41, and clearly disclose the small streaming loss in its release notes. Keep the deferred 6-thread retune separate. No further owner decision is needed for this release unless another genuine integrity or qualification issue emerges.

- **The failed results, which stand as recorded:**
  - The i9 preflight, VALID FAIL: Wikidata at 2 threads 1.0214 [1.0027, 1.0404] over 12 rounds, attempt `bench-release-preflight/20261230T093252Z-3445959c7edb` (`frontier/deltas/2026-12-30-release-0541-preflight-fail.md`).
  - Its one recheck, STANDS: 1.0036 [1.0011, 1.0061] over 640 rounds, attempt `bench-release-0541-wikidata-2t-i9/20261230T115953Z-b3edc8b80629` (`frontier/deltas/2026-12-30-release-0541-wikidata-2t-stands.md`).
- **Decision:** an exception to RELEASING §3.5 for that one cell, bound to the candidate and to v0.5.40:

release-preflight-waiver: 4e16f51447db5de00dfe1b5d7a854b1b9794f120 432979e7f2adf298bd5d4d08e7899fe8c97a7235

- **What it does not cover:** any other cell, candidate or release. Correctness and memory gates are unchanged, neither benchmark is run again, and the 0.5.41 release notes state the loss. The 6-thread retune stays with `pinned6-lazy-4-16-retune`.
- **Supersedes:** "No waiver" in the 10:22 UTC entry above, for this measured trade-off only.

## 2026-12-31: 0.5.42 may ship with a text loss at one thread on the Xeon 8573C, for that release alone

- **Source:** Louis, in the project chat on 31 December 2026 (RULES A4, D), after the question on `release-0-5-42`'s claim card.
- **Observed:** 2026-12-31, 09:07 UTC.
- **The words, verbatim:**

> I accept the documented 2.4% single-thread text regression on Xeon 8573C as a release-specific trade-off for C4, not a general policy waiver. Continue the registered 0.5.42 i9 sweep and preflight, preserve all verdicts and disclosures, and publish if the remaining gates clear. Escalate genuinely new regressions or integrity issues, not the already accepted result.

- **The accepted result, which stands as recorded:** `text` at one thread, 2.4% [1.3, 3.5] more wall time on a Xeon Platinum 8573C, in the paired Benchmark 52914275690 of candidate `970c8c7c5d572916c24299b230d36b170ace6c0e` against v0.5.41, `e29814536da3d462767b2eb2032c88b2379842aa` (`frontier/deltas/2026-12-31-release-0542-benchmark-text-loss.md`).
- **Decision:** an exception to PERFORMANCE-POLICY §2 for that one cell of the paired Benchmark, bound to that candidate and base.
- **What it does not cover:** the i9. The §5c sweep and the §3.5 preflight keep their frozen rules, so this entry carries no preflight waiver line, and a loss the preflight finds outside the policy goes back to Louis. It covers no other cell, candidate or release. The 0.5.42 release notes state the loss.
