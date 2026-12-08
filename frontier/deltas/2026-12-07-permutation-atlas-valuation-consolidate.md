claim: permutation-atlas-valuation
by: claude-code
outcome: done
evidence: master 42b7c1b8; frontier/atlas/catalog.json; frontier/atlas/valuations/; frontier/atlas/products/; frontier/atlas/constructors/; frontier/config.toml max_open_claims = 12

**What was asked:** a consolidation decision on permutation-atlas-valuation, which the brief listed among the oldest ideas over the backlog target, under elevated consolidation pressure.
**What I found:** the programme is not current. Of 85 receipts in `frontier/atlas/products/` and `frontier/atlas/constructors/`, 54 are not named in `catalog.json`. Six of those (30 November band-bipartite constructors and labelled return bands) are dispositioned in valuation records. The other 48 are dispositioned nowhere: 44 products (19 dated 2 December, 25 that landed on 6 December) and 4 constructors, two of them 6 and 7 December STOPs. All 48 describe themselves as unpriced. The pending 2 December OpenCells price cell was measured at fingerprint `a3608a9b`, and the default has changed since (#2663, 0.5.24), so it is stale as well as pending. The programme cannot be admitted now: 13 claims are open against `max_open_claims = 12`.
**What changed:** one dated paragraph in the claim's question, narrowing the next take to a family/scope import of the 48 receipts with exact sources, no prices or records. That step needs no Rust. The paragraph gives the admission route and how to regenerate the list. Status stays `idea`; catalogue, receipts and stop test are unchanged.
**What's next:** when an open slot frees, admit the programme and run one batch-import investigation; any new price waits for the ideal-parts renewal at the current fingerprint.
**Caveats:** "dispositioned" was tested by basename occurrence in `catalog.json` and `valuations/*.md`. A receipt cited only inside another receipt's import note would be counted as undispositioned; the importer should confirm each one.
**Incidents:** none
**Utility:** 1 | turns a stale "unaudited receipts" line into an exact, sized backlog and its admission blocker.
**Retain obligations:** 199f778a31d9 | narrowed: 48 undispositioned unpriced receipts await a family import once an open slot admits the programme
