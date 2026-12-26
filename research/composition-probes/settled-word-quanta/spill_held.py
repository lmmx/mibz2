"""F29. Reuse the locked prices only on the two choices."""

import json

from lab import FLAGS
from spill_prices import proposals, quote, table
from spill_trial import MODES, ROOT


def prices():
    forms = {v.key: v for v in proposals()}
    selected = json.loads((ROOT.parent / "f28/choice.json").read_bytes())["picked"]
    assert selected == list(MODES)
    for split in ("train", "held"):
        cells = {l: {k: quote(split, l, forms[k]) for k in selected} for l in FLAGS}
        if split == "train":
            old = json.loads((ROOT.parent / "f28/prices.json").read_bytes())
            for l in FLAGS:
                for k in selected:
                    assert json.loads(json.dumps(cells[l][k])) == old[l][k]
            continue
        t = table(cells, selected)
        (ROOT / "held.tsv").write_text(t)
        (ROOT / "held.json").write_text(json.dumps(cells, sort_keys=True, indent=1) + "\n")
        print(t)
        for k in selected:
            row = cells["D"][k]
            print(k, row["count"], row["raw"]["fast_heads"], row["reads"], row["products"])


if __name__ == "__main__":
    prices()
