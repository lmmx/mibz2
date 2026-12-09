# Receipt family import, 8 December 2026

Imports the 55 receipts that no `catalog.json` row or `frontier/atlas/valuations/` record referenced on master `8ff940c6` (49 products, 6 constructors; the 7 December consolidation counted 48, six more landed before the first pin `07791f63` on master `f1b469e8`, and constructor `2026-12-08-phi-certificate-run-budget` (#2765) landed after it) as catalogue `families` rows. Every row carries the exact commit that added its receipt (each was added once and never modified) and a one-sentence note taken from that receipt's own disposition. No price, record or lever is added: every one of these receipts is unpriced by its own account, and none carries a current matched C0/E0/E/g cell.

- `families.py`: the 55 `(path, id, note)` rows. The receipt is the authority; the note is a pointer.
- `apply.py`: regenerates the unimported set (every `frontier/atlas/{products,constructors}/*.md` basename absent from `catalog.json` and `valuations/*.md`), refuses on any mismatch with `families.py`, id collision or receipt edited after it was added, verifies `commit:path` exists, then appends rows in the catalogue's own `json.dumps(indent=2)` format. `--check` validates without writing.

Validation on this branch: `permutation_atlas.evaluate` over the edited catalogue verifies all 83 family sources at their pins (12 targets unchanged); `tests/test_permutation_atlas.py` 13 passed; `frontier.py check` clean.
