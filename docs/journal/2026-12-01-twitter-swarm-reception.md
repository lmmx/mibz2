# External reception: coordinator versus custodian — Twitter

1 December 2026. Documentary record of public reception of the maintainer's autonomous-swarm account. Companion to [the initial autonomous swarm reflection](https://github.com/lmmx/mibz2/blob/1a6fa775580b75b2b927b8ca5c63067a4c10ff6f/docs/journal/2026-12-01-autonomous-swarm-reflection.md) (PR [#1989](https://github.com/lmmx/mibz2/pull/1989)) and the separate [Bluesky reception record](https://github.com/lmmx/mibz2/pull/1993).

This is an accumulating source record, not a blog draft or permission to publish. The explicit blog hold in PR #1989 remains in effect.

## Exchange 1 — Follow-up: is a custodian a dispatcher?

The supplied capture shows a contiguous reply chain of four posts, beginning with a reader's comparison of the coordinator and custodian. The earlier conversation to which that comparison responds is outside the capture. The numbering here identifies posts in the record, not their original position in the wider Twitter thread. Text is transcribed verbatim; interface metadata is separate.

### T1 — Multiple Systems (@PLT_cheater)

ok so basically coordinator = 1 main agent doing work with mcp calls (maybe to subagents) but it still has the main reasoning thread

custodian = bug tracker + 1 guy who tells peer agents what bug to work on but doesn't reason about bugs itself?

### T2 — Louis Maddox (@permutans), reply to T1

No no, the custodian does not reason about them, it just batches spawning of participants in a wave to rate limit it (e.g wave of 20). The participants do the reasoning, handle a particular unit of work, push it and then disappear (e.g. Claude Code archives their sibling session)

### T3 — Louis Maddox (@permutans), continuation of T2

A coordinator would tell subagents what to work on, a custodian just holds custody for the batch to make sure that none get left stranded (e.g. unable to push their work or encounter some sort of blocker with declaring leases and so on, may intervene to unblock but never to work)

### T4 — Louis Maddox (@permutans), continuation of T3

The custodian is told “swarm” only (or some variant), meaning “make a wave of participants”. Each participant in a wave is told “take one” only, which in the lexicon [repo glossary] means “run a Python program that emits a markdown brief”, this incorporates priority signals etc.

#### T4 attachment — Custodian / participant / shared frontier diagram

The attachment is partially visible in the thread screenshot and supplied separately in full. The following reconstructs its labels and topology as text. The diagram was generated during the maintainer's ongoing editorial conversation on 1 December 2026, after the maintainer dictated the high-level account of custody, stigmergy and recruitment. The maintainer immediately reused it in this public reply. It is not a historical diagram extracted from an earlier repository file; this record preserves the actual illustration used in the exchange.

```text
                         Custodian
                      Session lifecycle
                              |
             +----------+-----+----+----------+
             |          |          |          |
        Participant Participant Participant Participant
          take one    take one    take one    take one
             ↕          ↕          ↕          ↕
                       Shared frontier
           Claims · Priorities · Leases · Evidence
          Independently read and rewritten by participants
```

The original diagram uses a grey rounded rectangle for the custodian, four green outlined participant rectangles, and a grey rounded rectangle for the shared frontier. Grey branching connectors link the custodian to each participant, and a separate green double-headed vertical arrow links each participant with the shared frontier. There are no direct task-assignment arrows between the custodian and the claims. Four participants are illustrative, not a stated launch limit.

**Caption (verbatim):**

The custodian creates and retires sessions. The participants independently select, acquire and perform work through the shared environment.

#### Capture metadata

- Platform: Twitter/X.
- Thread screenshot: `IMG_7539.jpeg`; full diagram: `IMG_7538.jpeg`. Both supplied by the maintainer. This entry preserves their textual content rather than committing the image files.
- Device clock visible in the thread capture: 14:51, Tue 1 Dec.
- T1: displayed as 1h; 1 reply and 11 views visible.
- T2: displayed as 5m; 1 reply and 11 views visible.
- T3: expanded post, timestamp 14:47 · 01/12/2026 · 10 Views; 1 reply visible.
- T4: displayed as 1m; lower portion of attachment and engagement metadata cut off in thread screenshot.
- Individual post URLs and the parent of T1 are not visible. Relative times and counts are capture-time observations, not a substitute for absolute post times.

#### Repository provenance and context

- [Swarm protocol: custody](https://github.com/lmmx/mibz2/blob/58a83dd64018ed762a4a40aac0e25a55d16a2457/frontier/SWARM.md#custody-the-launcher-standing-owner-authorisation) — custody is lifecycle housekeeping, not authority to assign, restart, collect or review substantive work. Custody and held work are mutually exclusive. Narrow preservation/recovery and incident-reporting duties qualify the simplified phrase “may intervene to unblock”.
- [Swarm protocol: launch](https://github.com/lmmx/mibz2/blob/58a83dd64018ed762a4a40aac0e25a55d16a2457/frontier/SWARM.md#launch) — the same instruction is given to fresh independent peers; the launcher allocates no work.
- [Frontier: the loop and lexicon](https://github.com/lmmx/mibz2/blob/58a83dd64018ed762a4a40aac0e25a55d16a2457/frontier/README.md#the-lexicon-how-to-ask-for-things-in-a-word-or-two) — the durable procedure behind the brief, work selection and acquisition. `take one` means a bounded contribution and clean departure, not merely printing a brief; the tweet supplies a compressed explanation.
- [Editorial intent, Themes 12–14, including the maintainer's preceding dictated account](https://github.com/lmmx/mibz2/blob/15a6d381f551c2e99813ac1deb6b7b052ed6774a/docs/journal/2026-12-01-autonomous-swarm-editorial-intent.md#theme-12--participants-and-custody-a-distinction-with-a-difference).
- The diagram's immediate source is the editorial conversation itself, as identified by the maintainer. Its visible text, relationships and caption are fully preserved above; no separate original conversation URL was supplied. The protocol references establish its technical context, not the location of a pre-existing copy of the diagram.

## Retrospective observation (not part of the transcript)

The reader's proposed distinction already removes substantive reasoning about bugs from the custodian, but still assigns it the function of telling workers what to work on. Thus the remaining ambiguity is not simply whether a manager reasons about the technical problem; it is whether a manager retains the authority to allocate work. The replies first distinguish batching and reasoning, then make the non-allocation rule explicit, then show the identical instruction and shared frontier in the diagram. This is a concrete reason for Part I to explain both lifecycle custody and the independent selection of work, rather than relying on the difference between the titles.

The maintainer reported that the diagram was useful for answering follow-up questions and had been included on Twitter. The evidence establishes that it was used in this exchange, not whether the reader subsequently accepted or fully understood the clarification. The rest of the Twitter conversation remains to be incorporated when supplied.
