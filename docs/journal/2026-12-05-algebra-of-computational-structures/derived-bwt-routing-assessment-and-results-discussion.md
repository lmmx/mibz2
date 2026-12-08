# Derived-BWT routing: assessment, completed experiment and results discussion

6 December 2026 — archive in the journal sequence following [the compatible cuts review exchange](https://github.com/lmmx/mibz2/blob/e200bdcdd89e8db1b36cd63b4fc9e057143acb9b/docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-reviews.md). Part I preserves the preceding ChatGPT response, including its archival receipt; interactive diagrams and cards are transcribed into static Markdown and equations. Part II preserves the owner-supplied completion report and subsequent reviews verbatim, including operational logs and commit references. The merged [investigation receipt](https://github.com/lmmx/mibz2/blob/3fca787273d16b9165b547284ad7e90f4378165d/frontier/atlas/products/2026-12-06-derived-column-routing.md) remains the authoritative experimental record. Review hypotheses are not new verified results or commissioning instructions. No experiment, claim or existing journal file is changed by this archive.

# Part I — ChatGPT assessment

The entire exchange has been committed verbatim to `master`, including the reviews, mathematical developments, corrections, experimental discussion and intervening commit reports.

**[Reviews of compatible cuts and equivariant clocks, and the derived-BWT experiment discussion](https://github.com/lmmx/mibz2/blob/master/docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis-reviews.md)**

Commit: [`e200bdc`](https://github.com/lmmx/mibz2/commit/e200bdcdd89e8db1b36cd63b4fc9e057143acb9b)

I checked the four intervening commits. They develop the experiment specification rather than preserve the conversation verbatim. The new 365-line archive therefore preserves the entire discussion without duplicating the specification itself.

Verified by readback. No existing files were changed.

---

## My reading of the mathematical developments

### 1. The review of the synthesis

Claude distinguishes mathematical correctness from success in mathematical unification. It accepts almost all the proofs but questions whether they belong to a common theory with computational consequences.

| Critique | Mathematical significance |
|---|---|
| Compatible separators | A sufficient condition for additive refinement, not a necessary condition for economical induction. |
| Exponential affine obstruction | A limitation of a particular representation, rather than of the underlying return operation. |
| Polynomial lifting | Changes the ambient space so that nonlinear section tests become linear observations. |
| Forest geometry | Establishes combinatorial generality without establishing economical coordinate acquisition. |
| Dendric languages | Introduces tree structure intrinsic to the language rather than imposed upon its rows. |
| Categorical constructions | Semantic equivalences do not automatically transport computational economy. |
| Clock cohomology | Establishes a gluing obstruction without solving navigation or emission. |

The polynomial lift and the introduction of dendric languages are the two most substantial mathematical contributions in this part of the review.

### 2. The stable-envelope conjecture and its obstruction

The subsequent exchange makes an important distinction between three kinds of closure.

**Closure under pullback**
\[
p\longmapsto p\circ T
\]
*Fixed powers preserve an observation space.*

↓

**Closure under guarded selection**
\[
x\longmapsto T^{r(x)}x
\]
*Variable return times select different powers.*

↓

**Closure under repeated induction**

*The resulting representation must remain economical when another section is taken.*

The first does not entail the second, and the second does not automatically entail the third.

Dot identifies the precise mathematical gap in the stable-envelope conjecture, and Claude accepts it. This is valuable because it exposes the missing operation rather than merely observing that a conjecture fails.

The nested-return identity offers a partial escape by retaining the original ambient system instead of repeatedly changing the representation. But this has been established only as a means of controlling section tests, not complete reconstruction.

### 3. The derived-BWT theorem

This is the most interesting new development in the exchange.

**Original cyclic text**
\[
T=r_1r_2r_1r_3r_2\cdots
\]
*Segmented at successive occurrences of a context \(w\)*

↓

**Derived word**
\[
D=abacb\cdots
\]
*Each letter denotes a complete return word.*

↓

**Derived BWT**
\[
R_{I(w)}=\operatorname{std}(L_D)
\]
*Under the theorem's ordering and primitive-cycle hypotheses.*

The significance is that context induction returns to the mathematical category of BWT inversion itself.

It exposes a potentially recursive relationship between word factorisation, first-return dynamics and standardisation.

The distinction from Open is also consequential:

- Open selects anchors according to the geometry of the last column.
- Context induction selects anchors according to the language of the forward contexts.
- The derived-BWT theorem supplies an additional stable-order relationship that arbitrary Open return maps need not possess.

The 75-row counterexample is particularly valuable because it prevents this relationship from being mistaken for something the existing decoder already does universally.

### 4. The separation of vocabulary, geometry and computation

The successive corrections establish three independent quantities.

| Quantity | What it measures |
|---|---|
| Return-word vocabulary | Number of distinct excursion spellings |
| Derived BWT run count | Complexity of the constant-word interval representation |
| Routing cost | Actual work required to find the next retained row |

Dendricity addresses the first. Clustering addresses the second. Neither alone determines the third.

This is another manifestation of the algebra of forgetting: knowing several exact structural properties does not necessarily determine the computational property of interest.

### 5. The encounter with existing mibz2 research

The experimental discussion becomes considerably more precise once the archived trigram investigations are recovered.

**Existing consumer results**

*116 held-out Wikidata blocks, warm standalone VM measurements.*

| | Time |
|---|---:|
| Packed trigram return table | 21.10–21.85 ms |
| Four-lane Open | 87.48–94.54 ms |

*With construction charged, the archived v4d endpoint constructor remained approximately 2.1× the cost of Open.*

The accounting identity for the batched constructor is useful independently of its performance.

It explains why a change from pointwise walking to collective backward extension does not necessarily reduce logical row work. It changes the access pattern, the opportunities for parallelism and the dependency structure.

The discovery of `v3_level_bwt` prevents the programme from repeating an already falsified computational realisation.

### 6. The final experimental position

The outstanding comparison is now unusually well isolated.

**Routing representation budget**

| Existing packed edge | 32 bits |
|---|---:|
| Approximate successor field | 15 |
| Remaining packed fields | 17 |

*Approximate successor field and remaining packed fields.*

| Coded representation target | 24 bits |
|---|---:|
| Approximate code bits | 12 |
| Remaining allowance for lookup support and exceptions | 12 |
| Saved | 8 |

*Approximate code bits and remaining allowance for lookup support and exceptions.*

| Required routing saving | Maximum consumer time |
|---:|---:|
| ≥25% | 1.25× |

The experiment now compares representations of the *same mathematical object*, holding the section, excursions and word dictionary fixed. That is a much cleaner question than comparing entirely different reconstruction strategies.

## My assessment

The most intellectually significant themes I would retain from this exchange are:

- **Lifting observations into an ambient algebra** rather than disjointising their domains.
- **Induction as passage between word systems**, through the derived-BWT theorem.
- **Separating structural invariants from representation-dependent costs.**
- **Recovering existing computational evidence before proposing new realisations.**

I would want to examine the precise hypotheses of the dendric return theorems, the polynomial lift, the derived-BWT correspondence and its extension to multiple necklaces before undertaking another synthesis.

I also take the verification-archive criticism seriously. The previous response's code needs durable repository preservation before its numerical claims can be independently reproduced from the journal. That remains unresolved by this archival commit.

I haven't independently reproduced the new mathematical or experimental checks here, and I have deliberately withheld a substantive response to the reviews. This assessment remains outside the journal.

---

# Part II — Owner-supplied completion report and subsequent reviews

it finished : 

Viewed task-9.log
Viewed swarm.py:2550-2858
Ran command: Check git remote, gh auth, and parent dir (`git remote -v && gh auth status && ls -la /home/antigravity/lmmx`)
Viewed swarm.py:1200-1350
Viewed swarm.py:550-750
Checked task Frontier brief, runs, and limits
Viewed task-9.log:1-23
Viewed task-9.log:1-254
Viewed task-9.log:1-300
Found subagents
Ran command: Publish swarm run record (`git rev-parse origin/master && python3 frontier/tools/swarm.py run start --mode swarm --requested 1`)
Ran command: Configure git identity and start run record (`git config user.name "Louis Maddox" && git config user.email "louismmx@gmail.com" && python3 frontier/tools/swarm.py run start --mode swarm --requested 1`)
Invoked subagent
Ran command: Record active swarm run checkpoint (`python3 frontier/tools/swarm.py run note 20261206T115151Z-5bb013 --started 1 --archived 0 --unarchived 1 --blocked 0 --state active --reason "pref swarm 1 (owner bound 1, swarm_size 80, master fcc84e6c; shared preference: pricing the derived-column routing representation — claim derived-column-routing, frozen registration research/permutation-product-probes/derived-column-routing/registration.md) started on hosted Antigravity devbox using own-clone recipe; 1 requested, 1 started, 0 refused, no refill or successor; native archives=0; physical retirements=0; verified terminal retirements=0; outstanding custody=1; bounded reactive join active, 0 wakeups armed"`)
Ran command: Arm two-hour custody deadline guard (`sleep 7140`)

Launched preference swarm `20261206T115151Z-5bb013` from current `origin/master` (`fcc84e6c`) on this hosted Antigravity devbox using the own-clone procedure in [SWARM.md](file:///home/antigravity/lmmx/mibz2/frontier/SWARM.md).

- **Requested / started / refused:** 1 / 1 / 0 (owner batch bound 1; configured `swarm_size` 80, `max_live_holds` 80, open / no quiet time; no refill or successor).
- **Shared preference:** pricing the derived-column routing representation — claim `derived-column-routing` ([registration.md](file:///home/antigravity/lmmx/mibz2/research/permutation-product-probes/derived-column-routing/registration.md)): exactness of the derived column plus the primary-row rule against the packed trigram fixture first, then coded column vs packed edges vs four-lane Open in the same timed run, decided by the frozen gate.
- **Own-clone directory:** `/home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1` (previously absent; outside the shared checkout).
- **Custody:** `native archives=0; physical retirements=0; verified terminal retirements=0; outstanding custody=1`. Custodian holds no work; bounded reactive join is active until Peer 1 completes or the two-hour custody deadline (`2026-12-06T13:51:51Z`).

Found Swarm Peer 1
Ran command: Verify Peer 1 own-clone checkout (`date -u +"%Y-%m-%dT%H:%M:%SZ" && git -C /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 rev-parse --show-toplevel && git -C /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 worktree list`)

Peer 1 own-clone preflight verified (`/home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1`, single isolated worktree); Peer 1 is running (`12:02:49Z`). Waiting reactively for completion within the custody deadline (`13:51:51Z`).

Found Swarm Peer 1
Ran command: Independent custody verification (`python3 frontier/tools/swarm.py depart --repo /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 && echo "=== EXIT_OK ===" && ps aux | grep -F "20261206T115151Z-5bb013-1" | grep -v grep || true && echo "=== ORIGIN CHECK ===" && git fetch -q origin master && git rev-parse origin/master && gh pr view 2518 --json state,mergeCommit,headRefOid,mergedAt && echo "=== HOLDS ===" && git ls-remote origin refs/heads/hold/* && git fetch -q origin refs/heads/hold/derived-column-routing && git show FETCH_HEAD:hold.json && echo "=== LAUNCHER STATUS ===" && git status --short`)
Ran command: Check peer worktree and stash state (`git -C /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 worktree list && git -C /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 status --short && git -C /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 stash list`)
Viewed task-52.log:1-494
Ran command: Verify origin hold release and process state (`git ls-tree FETCH_HEAD && git show FETCH_HEAD:lease.json && echo "=== LAUNCHER STATUS ===" && git status --short && echo "=== PS CHECK ===" && (ps aux | grep -F "20261206T115151Z-5bb013-1" | grep -v grep || echo "0 processes")`)
Ran command: Check lease.toml, claim state, and processes (`git show FETCH_HEAD:lease.toml && echo "=== LAUNCHER STATUS ===" && git status --short && echo "=== PS CHECK ===" && (ps aux | grep -F "20261206T115151Z-5bb013-1" | grep -v grep || echo "0 processes") && echo "=== CLAIM ON MASTER ===" && git show origin/master:frontier/claims/derived-column-routing.toml | head -n 20`)
Killed Swarm Peer 1
Found subagents
Ran command: Close swarm run record (`test -d /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1 && echo "clone_retained=yes" && python3 frontier/tools/swarm.py run note 20261206T115151Z-5bb013 --started 1 --archived 0 --unarchived 1 --blocked 0 --state stopped --reason "final: pref swarm 1 (owner bound 1, swarm_size 80, master fcc84e6c; shared preference: pricing the derived-column routing representation — claim derived-column-routing, frozen registration research/permutation-product-probes/derived-column-routing/registration.md) complete on hosted Antigravity devbox using own-clone recipe; 1 requested, 1 started, 0 refused, 0 blocked, 0 recovery requests, 0 incidents, no refill or successor; 1/1 independently verified (idle, depart --repo exit 0, single clean worktree, 0 stashes, 0 active clone processes, PR #2518 merged 59e7d258->3fca7872, derived-column-routing status=done, origin hold d7773b39 released=true) and individually physically retired via kill (0 active peers remain; clone retained intact on disk); native archives=0; physical retirements=1; verified terminal retirements=0; outstanding custody=0; bounded reactive join closed, 0 wakeups armed"`)
Listed 0 tasks

Preference swarm `20261206T115151Z-5bb013` is complete and closed (`state = stopped` on `origin/swarm/run/20261206T115151Z-5bb013`).

### Launch & Custody Summary
- **Batch:** 1 requested, 1 started, 0 refused, 0 blocked, 0 recovery requests, 0 incidents; no refill or successor; 0 wakeups armed; bounded reactive join closed.
- **Retirement accounting:** `native archives=0; physical retirements=1 (kill after verified own-clone depart); verified terminal retirements=0; outstanding custody=0`.
- **Independent verification performed before retiring Peer 1:**
  - Native subagent state observed `idle`; 0 active processes referencing `/home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1`.
  - Custodian read-only departure check (`python3 frontier/tools/swarm.py depart --repo /home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1`) exited `0` (`redundant: master`, `untracked or changed: 0; stashes: 0; worktrees: 1`, `departure: work preserved`).
  - Verified on `origin`: PR #2518 (`MERGED` at `2026-12-06T12:34:52Z`, exact head `59e7d2587400f5a9e513c6f144657915edcd7e54` → `origin/master` `3fca787273d16b9165b547284ad7e90f4378165d`); `frontier/claims/derived-column-routing.toml` at `status = "done"`; origin lease `refs/heads/hold/derived-column-routing` (`d7773b39`) verified `released = true`.
  - Peer 1 individually physically retired via `kill` (0 active subagents remain); own clone `/home/antigravity/lmmx/peers/20261206T115151Z-5bb013-1` retained intact on disk. Custodian held no work and launcher checkout `/home/antigravity/lmmx/mibz2` remains clean.

### Peer 1 Contribution (Merged in PR #2518 → `3fca7872`)
- **Exactness gate:** `150/150` synthetic tests PASS (`15` fixtures × `10` arms, `0xA5` poison prefill) and `116/116` held-out Wikidata blocks anchor-exact (`2,832,044/2,832,044` anchors) and `1,160/1,160` byte-exact vs `mibz2::bwt::walk` (primary-row cases: `Inside=5`, `OutsideMeeting=111`, `OutsideDisjoint=0`).
- **Frozen gate verdict — PASS via `derived_select_rle_u8`** (4/4 valid cells, `packed_edges` control spread ≤ `1.25`):
  - Routing bytes: `5,847,585 B` vs `11,328,176 B` (`0.5162×`, `-48.38%`, clearing `<= 0.75×`).
  - Consumer medians vs `packed_edges`: `1.2111×` base warm, `0.9596×` base cold, `1.1676×` native warm, `0.9272×` native cold (clearing `<= 1.25×` in all 4 cells).
- **Published on `origin/master` (`3fca7872`):** probe crate, `INVESTIGATION.md`, raw TSVs/census/audit/`SHA256SUMS` under `research/permutation-product-probes/derived-column-routing/`, product receipt `frontier/atlas/products/2026-12-06-derived-column-routing.md`, delta `frontier/deltas/2026-12-06-derived-column-routing.md`, and follow-on constructor idea claim `frontier/claims/derived-column-rle-constructor.toml`.

dot says:

**Finished and passed.** [PR #2518](https://github.com/lmmx/mibz2/pull/2518) is merged, the claim is done, and the peer released its hold.

On all 116 held-out Wikidata blocks, the winning representation decoded exactly. Against the packed table it used **48.4% fewer routing bytes**, or **14.9% less total table space** with the shared dictionary included. It was **17–21% slower warm** but **4–7% faster cold**, clearing the frozen gate in all four valid cells. [Benchmark receipt](https://github.com/lmmx/mibz2/blob/3fca787273d16b9165b547284ad7e90f4378165d/frontier/atlas/products/2026-12-06-derived-column-routing.md)

The result is for a **prebuilt table**, not a decoder speedup. It earns the next question, not adoption: can a constructor build just the derived runs cheaply enough to compete with Open once construction is charged? That’s already recorded as an idea claim. Nothing for you to unblock.

—-

claude says:

I checked the receipt. The result holds up, and on the 116 blocks it can be read straight against the earlier numbers. Here's what I'd take from it, plus one observation that changes the follow-up claim.

**What the result shows:**
- **Routing bytes roughly halved, as predicted.** My pre-registered prediction was about half the routing bytes, paid for with a slower warm consumer, and that's what happened. What I didn't predict is the cold result: about 4–7% *faster*. A smaller table means fewer cache misses, so the benefit should grow under cache pressure. That points towards a multi-worker decoder sharing L3, though nobody has measured that yet.
- **The warm pass is narrow.** Baseline warm came in at 1.21× against a 1.25 limit, and the native-warm control spread was 1.2472 against a 1.25 validity limit. The pass is legitimate under the frozen rules, but the robust findings are the halved routing bytes and the cold speedup, not the warm margin.
- **The derived column's run count turned out to matter after all, for this representation.** The winning arm stores one successor per run of the derived column instead of one per anchor. That works because each run moves as a block with slope +1, which is exactly what the derived-BWT theorem says. The runs number 26% of the anchors. Dot was right that run count isn't a routing-cost lower bound in general (the alternating-column case). Here it's exactly what makes this representation cheap.

**An observation for the constructor claim.** v4d's census on the *same* 116 blocks reports **741,512 surviving bands**. This receipt reports **r_D = 741,399 derived runs**. The two differ by 113, which is about one per block and plausibly the primary-row handling. If that difference checks out, **v4d's endpoint elimination already produces the derived column's runs**. Its surviving bands *are* the runs of the derived column.

That reframes the idea claim `derived-column-rle-constructor`. The question isn't whether word codes can be obtained more cheaply than v4d does. It's what v4d costs if it writes its bands straight into the run-coded table and skips the per-anchor edge and word materialisation. That only removes v4d's table and materialisation phases (roughly 40% of its construction time). Elimination (about 48%) stays. So expect an improvement over 2.1× Open, but probably not parity, unless elimination itself gets cheaper, which is what the existing v5 line is working on.

**Literature worth naming in that claim.** Band-head checkpoints plus an offset within the run is essentially Nishimoto and Tabei's **move structure** (ICALP 2021), applied to the derived run-length BWT. Their balanced form finds the next run with a short forward scan instead of a rank query. That could recover some of the warm-cache gap.

Do you want me to add the band-count check and the move-structure pointer to the idea claim's premises, so whoever takes it starts from there?

—-
