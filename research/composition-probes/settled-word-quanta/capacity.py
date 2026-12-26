"""F2. Count admissible carrier shapes, including unused codes and rollback IDs."""
from collections import Counter
import hashlib
import json

import numpy as np

from control import TRAIN
from geometry import traces
from lab import FLAGS, HOME

CAPS = (1024, 4096, 16384)
CUTS = (65, 129, 257)


def classes(width):
    return (width > 16).astype(np.int64) + (width > 128)


def fits(width, payload):
    # Necessary capacity, not an assignment. Charge sentinel == all ones.
    # Four bits use 1..15 directly and 0 as an escape (incl. len=0,16).
    # Five bits also distinguish zero, width 16 and both LONG categories.
    bins4 = np.bincount(np.where(width < 16, width, 0), minlength=16)
    bins5 = np.bincount(np.where(width <= 16, width, classes(width)+16), minlength=32)
    stop = (1 << payload) - 1
    return {
        "12+2": payload >= 14 and len(width) <= 4096,
        "10+4": payload >= 14 and bins4.max() <= 1024 and bins4[15] < 1024,
        "9+5": payload >= 14 and bins5.max() <= 512,
        "width1023": payload >= 14 and bins4.max() < 1024,
        "dict1023": len(width) < 1024,
        "dense4": 16 * len(width) <= stop + 1 and
                  (16 * len(width) <= stop or width[-1] != 15),
        "dense5": 32 * len(width) <= stop + 1,
    }


def capacity(layout):
    c, peaks, fits_rows = Counter(), Counter(), Counter()
    transitions = np.zeros((3, 3), dtype=int)
    bins = np.zeros((2, 19), dtype=int)
    activity = {f"{k}..{cap}": Counter() for k in CUTS for cap in CAPS}
    sha = hashlib.sha256()
    for t in traces("train", layout):
        r, orig, widths = t.row, t.original, t.widths
        bits = min(16, 32 - r["bits"])
        assert 1 <= bits <= 16 and len(widths) <= 2**bits - 1
        ids = HOME / f"preedit-{layout}/{r['open']:04}.ids"
        sha.update(hashlib.sha256(ids.read_bytes()).digest())
        restored = np.fromfile(ids, dtype="<u4").astype(np.int64)
        bands, before = int(restored[0]), restored[1:]
        assert len(before) == len(widths) - orig and (before < orig).all()
        freq = np.bincount(t.codes, minlength=len(widths))
        old, new = widths[before], widths[orig:]
        np.add.at(transitions, (classes(old), classes(new)), 1)
        a, b = fits(widths[:orig], bits), fits(widths, bits)
        for name in a:
            fits_rows[name + "_before"] += int(a[name])
            fits_rows[name + "_after"] += int(b[name])
            fits_rows[name + "_overflow"] += int(a[name] and not b[name])
            fits_rows[name + "_bytes"] += r["program_bytes"] * int(b[name])
        c.update(dict(
            bands=bands, blocks=1, output=r["program_bytes"],
            raw_dict_bytes=17*orig+r["seal_long_bytes"],
            edited_dict_bytes=17*len(before)+r["edit_tape_bytes"],
            raw_edited_payload=old.sum(), new_edited_payload=new.sum(),
            edits=before.size, one_edit=(freq[orig:] == 1).sum(),
            edit_class=(classes(old) != classes(new)).sum(),
            edit_len=(old != new).sum(),
            edit_zero=(new == 0).sum(), edit_nonsingle=(freq[orig:] != 1).sum(),
            short_escape_visits=freq[(widths == 16) | (widths == 0)].sum(),
            short_escape_entries=((widths == 16) | (widths == 0)).sum(),
        ))
        c["payload_" + str(bits)] += 1
        for key, x in dict(raw_dict=orig, final_dict=len(widths),
                           exact_width=np.bincount(widths).max(),
                           bucket4=np.bincount(np.where(widths < 16, widths, 0)).max(),
                           bands=bands, dict_long=(widths > 16).sum()).items():
            peaks[key] = max(peaks[key], int(x))
        w = np.where(widths <= 16, widths, classes(widths) + 16)
        bins[0] += np.bincount(w, minlength=19)
        bins[1] += np.bincount(w[t.codes], minlength=19)
        stops = np.array(list(t.tiles()))
        lengths = t.lengths
        for k in CUTS:
            for cap in CAPS:
                q = activity[f"{k}..{cap}"]
                pick = (lengths >= k) & (lengths <= cap)
                chosen = (widths >= k) & (widths <= cap)
                tile = np.add.reduceat(pick, np.r_[0, stops[:-1]])
                assert int(tile.sum()) == int(pick.sum())
                assert tile.max() <= (32768-1)//k + 256
                q.update(dict(visits=pick.sum(), bytes=lengths[pick].sum(),
                              entries=chosen.sum(), entry_bytes=widths[chosen].sum(),
                              entry_tail=(widths[chosen]%64+64).sum(),
                              cap_blocks=(widths > cap).sum() > 0 and 1 or 0,
                              uncapped_block_bytes=r["program_bytes"] if widths.max() <= cap else 0,
                              active_tiles=np.count_nonzero(tile)))
                q["peak"] = max(q["peak"], int(tile.max()))
    assert c["blocks"] == TRAIN and transitions.sum() == c["edits"]
    assert bins[1].sum() == 13042101
    return dict(all=c, peaks=peaks, capacities=fits_rows, edit_transitions=transitions.tolist(),
                widths=bins.tolist(), actions=activity, ids_digest=sha.hexdigest())


if __name__ == "__main__":
    d, j = [capacity(layout) for layout in FLAGS]
    assert d == j
    print(json.dumps(d, sort_keys=True, indent=2, default=int))
