# Are the output pages private dirty at the worker barrier?

26 December, readback only. The first [map intervals](RESIDENT.md)
left this question open in four ×4 runs. A different
[presence experiment](PRESENCE-RULE.md) checks flags page by page.
The first default control from that experiment saw all payload
pages present from the end of the epoch on. Presence alone does
not imply private dirty. Use exactly the second experiment, never
mix its flags with the earlier calls. Searches at `a60552acc`
included `private dirty`, `smaps_rollup`, `destination pages`,
`resident fraction`, `non-output faults` and `released ranges`.
No more decoder runs, clocks or page observations for this test.

At the end of work, after dropping carried state, after shrinking
and on return, check all independent references on every page lying
**wholly** inside the final output. Use its measured alignment
in each process. For each virtual map let

* P be the number of those whole pages with a nonzero witness byte
  inside the final data and present at this boundary.
* R be the map's resident pages and D its private dirty pages.

For ordinary, stable, resident anonymous pages, each nonzero page
excludes a shared zero mapping. At most R−D resident pages anywhere
in that map can be outside its private dirty set. Hence

    max(0, P − (R − D)) ≤ private dirty in the witnessed set ≤ min(P, D).

Sum across disjoint maps. Use separate bounds if there are whole
pages without such a witness. Establish normal writable private
anonymous mappings in smaps and verify no swap, missing PTEs or
special page sizes, using only the earlier observations. Require the
same output in the same allocation at every boundary, validated
before using the byte witnesses. The decoder has completed its
writes at the first boundary. Check this in both staged sources.
The observations are sequential. Any interpretation depends on
unchanged pages through the two queries, since neither query is
an atomic snapshot. Do not classify unwitnessed pages as clean.

Forecast no all-zero whole page on any file. Expect D = R in every
map overlapping these whole pages and all whole pages forced
private dirty at every boundary in these four files × two roles ×
two layouts. Any residual uncertainty remains unknown. Report
exceptions. Test tightness on arbitrary small maps, including
partial pages, clean residents and holes in the witness set. No
extrapolation to fault counts, bandwidth or the workstation.
