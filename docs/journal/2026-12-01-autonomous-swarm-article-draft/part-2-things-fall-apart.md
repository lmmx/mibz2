# Part II — Things Fall Apart

> **DRAFT FOR OWNER REVIEW ONLY (UNPUBLISHED).** Instalment 2 of a planned blog series (final series length and later instalment boundaries remain provisional; see the [internal draft index](README.md) and [editorial apparatus](editorial-apparatus.md)). Prepared outside `docs/site/` under the owner's 1 December 2026 drafting authorisation; publication, scheduling, cross-posting, and venue remain reserved for separate owner approval.

*The smallest unit worked almost immediately; what broke was concurrency, cross-harness preservation, accidental global barriers, and physical compute ceilings.*

---

One surprise of moving to an acentric swarm was how well the smallest unit worked. Give a single fresh participant a well-framed claim, a frozen stop test, and straightforward departure instructions, and it usually executes cleanly and hands its work back. The difficulties rarely lay inside one model's reasoning about a bounded task. What broke was everything *around* the individual participant: concurrency, preservation checks across different harnesses, global barriers that quietly re-introduced centralisation, physical host contention, and collective cadence.

I had no playbook for this; most of the machinery was improvised from concrete failures as they hit. Five episodes show how a clean idea collides with distributed reality—and how each failure forced a sharper invariant rather than a return to manual supervision.

---

## 1. Apparent completion is not durable preservation

In our first bounded flux run in late November, ten Claude Code siblings completed their contributions. Seven archived cleanly. Three refused to archive because the harness's native `unpushed_work` flag still read true, even though their pull requests appeared merged or closed and their branches sat visibly on GitHub ([custody-recovery claim](https://github.com/lmmx/mibz2/blob/master/frontier/claims/custody-recovery.toml) and [delta](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-11-28-custody-recovery.md), integrated in [PR #1438](https://github.com/lmmx/mibz2/pull/1438)).

That discrepancy could easily have tempted a shortcut: trust the merged pull request, override the flag, and reclaim the three occupied slots. We resisted doing so, and an inspection of those three checkouts proved why the conservative flag was right to complain. All three sessions held a stale local main branch left over from clone time—harmless, because its tip was already on the remote—but two of them *also* held genuinely local-only commits that existed on no remote branch: one was a local rebase of a closed duplicate pull request, and the other was a fetched head of a pull request that had been squash-merged (leaving the original commit hash unreferenced on origin even though its content had been integrated).

The repair separated two concepts we had previously blurred: *preserved work* versus *zero local branches*. We built a read-only departure audit (`swarm.py depart`) that fetches fresh remote state and inspects every local branch, detached HEAD, stash, untracked file, and extra worktree, classifying references as either redundant (tip already reachable from a live remote branch) or unpreserved. A [verbatim recovery request](https://github.com/lmmx/mibz2/blob/master/frontier/SWARM.md#custody-the-launcher-standing-owner-authorisation) instructed each stranded session to push any unique local commit non-destructively onto a preservation branch, prune only verified redundant references on a clean worktree, and recheck. All three stranded sessions cleared the native flag and archived within minutes—bringing the run to ten of ten archived without once weakening or bypassing the harness's safety predicate.

---

## 2. Portability breaks literal rules

The swarm rules had been drafted in Claude Code, whose cloud runtime provides first-class sibling session creation, inspection, archival, and a binding unpushed-work flag. The moment I tried to run the same swarm across Antigravity and Codex, literal assumptions shattered.

In Antigravity's hosted Linux devbox, cloned `self` agents existed, yet the runtime explicitly restricted them to a single inherited workspace and exposed process termination rather than a non-destructive archive or preservation flag ([incident `2026-11-29T111000Z-7a4e1c`](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-11-29T111000Z-7a4e1c.md)). Because the protocol forbade peers sharing a checkout, an early preflight rightly launched zero peers and fell back to one solo contribution. The way out was realising that isolation is a property of *Git state*, not the outer filesystem. Under the [own-clone protocol](https://github.com/lmmx/mibz2/blob/master/frontier/SWARM.md#equivalent-independent-peers-owner-decision-29-november-2026), every peer runs in the inherited workspace but immediately clones a fresh, single-branch repository into its own distinct directory outside the shared checkout. The custodian then runs the exact same read-only departure audit externally against each peer's clone, retiring an idle peer individually only after exit code zero confirms zero unpreserved state.

Hosted Codex hit two separate obstacles on 30 November—and keeping them distinct mattered. First, the cloud environment's outbound host allowlist permitted Git pushes to GitHub yet blocked its REST API host, preventing the frontier tool from reading open pull requests. Because safe admission requires live pull request visibility, the launcher halted at preflight; that outbound allowlist remains an [open infrastructure decision](https://github.com/lmmx/mibz2/blob/master/frontier/claims/codex-env-github-api.toml) rather than something the repository can hack around. Second, where peer collaboration tools *were* reachable, Codex exposed six available peer slots and observable turn completion, but no archive operation (and no accessible local daemon socket or writable session database; [incident `2026-11-30T114003Z-ed44c9`](https://github.com/lmmx/mibz2/blob/master/frontier/incidents/2026-11-30T114003Z-ed44c9.md)). Its launcher properly stopped after starting one peer rather than running blind.

The architectural lesson was to strip provider vocabulary out of the invariants. A qualified peer is defined by operational independence—isolated context, isolated checkout, atomic ownership, observable completion, and independently verifiable preservation—never by whether a vendor calls it a sibling, a subagent, or a clone. For finite runs without a native archive, we defined **verified terminal retirement**: independently confirm terminal turn completion, verify merged work or handoff and hold release on origin, audit the peer's clone read-only, leave the checkout intact, never reactivate the peer, and report verified terminal retirements strictly *separately* from native archives. Portability does not mean pretending every harness has feature parity, nor silently relaxing custody where a tool is missing.

---

## 3. When a global barrier accidentally recentralises the swarm

The most instructive failure was entirely our own fault. When we first implemented pulsed generations, the controller checked a simple global condition before opening the next generation: every other run record in the repository had to be in the *stopped* state.

On 30 November, an active Claude pulse finished its fourth generation cleanly: 32 of 32 siblings archived, and both queued workstation benchmarks had returned their exact-pin evidence bundles. Every genuine dependency of the pulse was clear. Yet the controller refused to open generation five ([cross-swarm barrier diagnosis](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-11-30-pulse-cross-swarm-barrier.md)). The sole blocker was an unrelated ordinary reswarm run (40 peers started, 35 still active) launched by a different custodian. A boolean predicate meant to enforce prior custody had quietly coupled independent lifecycles across the entire repository—recreating global serialisation in the very system built to escape it.

A related capacity collision appeared when raising ceilings: a single large wave ceiling risked letting one harness absorb the repository's available room. We separated those quantities explicitly—an ordinary wave ceiling of 40 per harness ([`swarm.toml`](https://github.com/lmmx/mibz2/blob/master/frontier/swarm.toml)) alongside a repository-wide ceiling of 80 exclusive work holds ([`limits.toml`](https://github.com/lmmx/mibz2/blob/master/frontier/limits.toml)), since holds and sessions measure different quantities: participants without a hold can review, explore, or synthesise—and replaced the single-pulse lock with a compare-and-swap registry admitting concurrent independently clocked pulses (initially up to two). Narrowing the generation barrier ([delta](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-11-30-pulse-local-custody-barrier.md), merged in [PR #1808](https://github.com/lmmx/mibz2/pull/1808)) separated *local custody* (this custodian must account for all of its own current and prior peers) from *genuine shared material constraints* (actual live holds, pending arrivals, distinct eligible work, provider headroom, and exact-pin workstation evidence).

---

## 4. Keeping the invariant when custody goes dark

Distributed systems also suffer unglamorous failures: sessions reconnect and lose their private handle inventories. When an active Codex pulse expired after a reconnect left its native inventory unreadable, its stale recruiting record sat on the registry. Rather than manually marking the missing peers "archived" or wiping the record to unblock future work, we added a reviewed cross-checkout administrative closure that operated strictly *after* the original custody deadline had passed ([applied recovery delta](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-01-pulse-reconnect-drain-recovery-applied.md), [PR #1987](https://github.com/lmmx/mibz2/pull/1987)). On 1 December at 11:42 UTC—fifteen seconds past the original 11:42:00 deadline—the controller appended one closure commit, freeing the recruiting registry while preserving both original deadlines, every budget counter, and both peer bindings intact. Its two charged starts stayed explicitly recorded as *unresolved* rather than fabricated retirements, and a read-only admission check afterwards continued to refuse unknown capacity. The repair succeeded precisely because it did not lie about what it could no longer observe.

---

## 5. When launch capacity outruns physical compute

Even after own-clone isolation worked cleanly on Antigravity, scaling it straight to the configured wave target exposed a boundary that protocol rules alone cannot dissolve: physical compute on a shared host.

On 1 December, we launched an Antigravity swarm of 40 independent own-clone peers on a single hosted devbox ([run ledger `20261201T183807Z-54164e`](https://github.com/lmmx/mibz2/blob/swarm/run/20261201T183807Z-54164e/run.json)). Every one of the 40 peers instantiated cleanly in its own clone—proving that the harness could spawn them and that Git isolation held. Watching the run unfold, however, I saw peers queuing behind clone operations and waiting on `frontier.py brief`. The custodian reported severe CPU oversubscription on the shared devbox—load averages roughly four times available vCPU capacity—while memory stayed stable without immediate paging pressure. (To keep the evidentiary boundary clear, those figures are the custodian's reported observations during the run, not independently archived telemetry or proof that CPU contention was the sole cause of every delay.)

I issued a hard stop. By the time the administrative draining record was committed ([commit `060682a2`](https://github.com/lmmx/mibz2/commit/060682a2cb3bb8234da7e5f80943fe27305bd989)), one integration ([PR #2006](https://github.com/lmmx/mibz2/pull/2006)) had safely merged and released its lease, while the draining commit explicitly left native custody and local preservation unverified pending evidence—keeping all 40 peers marked unresolved rather than pretending a stop request equals verified departure or recovered capacity.

The episode sharpened a three-way distinction that is easy to blur when talking about "swarm size":

1. **Harness launch capacity** — how many concurrent peer sessions the runtime allows you to instantiate (here, all 40).
2. **Physical computational capacity** — the CPU, memory, and disk I/O actually available where those peers run (tightly bounded when 40 peers share one devbox).
3. **Frontier absorption capacity** — how many distinct uncontested claims, reviews, and atomic integrations the repository can usefully absorb at once.

Running smaller waves across separate devboxes is a natural prospective response—and one we are beginning to test—though it remains a prospective adjustment rather than a demonstrated fix.

![Figure 3: Narrowing the Pulse Barrier and Separating Three Distinct Capacities](figures/fig3-pulse-barrier-and-capacities.svg)

*Figure 3 — Top & middle: how a global lifecycle guard reproduced centralisation on 30 November, and how scoping it to local custody plus genuine shared constraints decoupled independent runs. Bottom: the three separate capacities exposed by the 1 December 40-peer shared-devbox run. Shared native headroom, physical host resources, and hold ceilings still constrain concurrent runs whenever genuinely contested.*

---

## From messages to availability, and the symptom repairs could not cure

Working through these breakdowns clarified what "event-driven" really means in a stigmergic repository. Early on I wondered whether agents needed event subscriptions or push notifications—a thought echoed in James Urquhart's *Flow Architectures* (a kindred reading lead on streaming and event-driven systems, though our repository is not an event-streaming broker). In practice, the deeper refinement proved to be [**availability, not reawakening**](https://github.com/lmmx/mibz2/blob/master/research/event-stigmergy-shadow/README.md#refinement-availability-not-reawakening). When a new file arrives, a benchmark bundle returns, or a pull request opens, the system does not need to wake the specific worker that touched that topic yesterday. It simply makes the newly unlocked action visible in the shared state for whichever capable participant arrives next.

Despite the turbulence of building the machinery on the fly, the architecture did produce concrete software improvements—for example, our 1 December release (`v0.5.23`) measured 11 to 13% faster wall time at 8 and 10 threads and 8 to 10% faster at 12 and 16 threads on the Wikidata benchmark on my desktop workstation ([release completion record](https://github.com/lmmx/mibz2/blob/master/frontier/deltas/2026-12-01-release-0-5-23-complete.md)). Yet even as individual lifecycle bugs were fixed and releases shipped, a subtler pathology appeared. After I decomposed our release procedure into separate small tasks, releases began to lag and stall overnight even while dozens of participants stayed busy elsewhere. In one overnight stall (`v0.5.18`), accepted software sat on the main branch behind an unreviewed preflight check while a blocked release card caused the status board to report *"Release due: nothing."*

No fix to session archival, host sizing, or Git locking could solve that problem, because nothing had crashed. The swarm was active, yet it had lost its shape. Before turning to how we taught the environment to sense and regulate that shape, it helps to look closely at the shape of the research problem itself—because changing how agents organise and changing how a combinatorial problem is decomposed turn out to be two halves of the same shift.

---

*Internal draft navigation: [← Part I — Dropping the Coordinator](part-1-dropping-the-coordinator.md) · [Draft Index](README.md) · [Part III (provisional) — The Shape of the Work →](part-3-the-shape-of-the-work.md)*
