# Editorial coverage as sensed pressure

Owner direction, 29 November 2026. The blog should arise from the research's demonstrated findings and their public coverage, not from individual instructions to write posts. This is an observational extension of the existing [blog board](README.md#the-blog-board), not a new queue, approval stage, quota, scheduler, publishing authority or assignment. Maintain the existing distinction between a positive finding/advance and mere process narration.

## The three conditions

At a fresh shared-state checkpoint, sense (1) research actually being pursued, (2) a demonstrated positive result or method already put to use, and (3) whether the outside reader can already learn that finding from the published corpus. The first two together attract a **coverage check**. Neither an interesting idea nor a new PR by itself establishes news. If the semantic check finds missing coverage, the residual attracts publication or an update. If the topic is already explained, there is no article to invent.

The reader in `tools/editorial_pressure.py` joins the current open/review/blocked cards and held/pending ideas with structured positive verdict deltas they actually reference (premises or links, exact evidence paths). The same result used by many active cards is one coverage candidate. This is deliberately an evidence-linked discovery signal, not a machine claim that every PASS is publishable. An independent participant reads the source evidence, tests that the finding is positive, materially useful and actually demonstrated, and checks the article corpus. A CI PASS alone is not proof of a theoretical discovery or default-path gain. Old unstructured findings can be made intelligible using the existing research card's optional structured relationship data, not a blog task:

```toml
[[public_findings]]
finding = "A plain, bounded statement of the demonstrated finding."
kind = "discovery" # or advance, under the existing board rule
scope = "What was demonstrated, what remains experimental or prospective."
evidence = ["docs/journal/.../measured-result.md"]
use = ["docs/notebook/.../actual-application.md"]
activity = ["frontier/tools/..."] # or the actual current result/implementation record
```

The three path lists point to actual durable material, not promises, and must exist on the observed trunk. A dormant idea needs a distinct current activity record to qualify through this route; a proposal itself is not evidence of that activity. These declarations are claims about evidence, not self-certifying truth. Re-read the primary sources; do not use a title, owner enthusiasm or a proposed feature as proof. A documented historical method may be demonstrated even if its newest application or automation is not. Keep those scopes apart.

## Compare against the actual published work

`brief` reports the snapshot of all dated posts in docs/site/blog, including older posts without cards, plus exact source-link leads. A source link is not coverage: the finding may appear only as a citation, a different result, or be superseded. Likewise no matching link does not prove absence. Search titles, the actual text and technical companions by meaning; use links and source references to find likely matches, then check what the reader learns, not just whether the words occur. Existing drafts and cards are also checked to avoid competing work.

A participant records a semantic assessment in `frontier/editorial/<topic>.json`, where topic and evidence fingerprint are printed by the sensor. This is evidence about the published medium, not a task. Use:

```json
{
  "topic": "<printed key>",
  "evidence_fingerprint": "<printed fingerprint>",
  "blog_tree": "<full git tree SHA for docs/site/blog at the assessed master>",
  "disposition": "covered",
  "posts": {"docs/site/blog/<article>.md": "<exact blob SHA>"},
  "reason": "Which section conveys the finding to a reader, or precisely what is missing."
}
```

Dispositions: **covered** (adequate, exact post and section), **gap** (distinct positive finding absent after checking the corpus), **update** (existing article needs a material addition or links; name it), **not-news** (not positive, already routine, speculative or insufficiently evidenced). For gap/update the assessed full blog tree must still match; for covered the named post blobs must still match. An unrelated new article does not invalidate a covered assessment. Changed evidence invalidates all dispositions; changed corpus reopens absence claims. Use `git rev-parse origin/master:docs/site/blog` and `git rev-parse origin/master:<post path>` for exact identities. No invented disposition from lexical similarity. If the evidence or corpus is unavailable, report unknown, not uncovered or settled.

## From pressure to public exposition

CHECK is ordinary, independently takeable coverage assessment, not a requirement to write a post. GAP and UPDATE attract work through the existing blog board; a participant decides whether to create/admit a card or improve an existing one, using standing publishing authority. Add the printed topic key to `editorial_topics = ["<key>"]` on an existing or new card; a live card then accounts for the pressure without creating another article. When an article is published, update the coverage receipt with the actual source blob and the section it covers. A pending card is not publication. A closed card without actual coverage does not permanently extinguish the signal. If two candidates share the same reader finding, one card may carry both keys; choose the same content, not separate posts per evidence source. For costly unheld assessment, use the existing deterministic exclusion convention with a branch derived from the printed key (no force, refresh if it exists); for article work use the ordinary claim/board rules. Preserve the one-in-progress limit, site/prose/render checks, accurate experimental/default status, and the release-reader practice of updating earlier articles and linking both ways. No fixed writing quota, author, elevated safety priority, launch supply or extra approval. The sensor is advisory research/editorial attraction, not CODE RED.

## Example of the distinction

The November 25 ideal-parts experiment and its factorial interactions are already described in the public complementary-bottlenecks article and technical companion. A distinct historical use or finding may merit an update; the new automatic renewal implementation is not itself proof that repeated renewal has worked. Do not publish a duplicate explanation or claim the new feedback loop is experimentally validated merely because code for it exists. Let the same evidence and coverage comparison decide. No blog card is created by this protocol.
