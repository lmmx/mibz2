"""Price the separator-parse inversion (SPI) bodies with the frozen MODEL.md prices (x1 ms; constructor first).

Reads out/spi-x1-train.agg.json (pooled TRAIN counts from the exact run-only constructor spi_build.py; scaled to
x1 by the Open-visit ratio 26,567,581 / TRAIN m).  Every term is a triple (central, low, high).  For costs the
net's low end uses the high cost; for the removed shipped stages it uses the low value.
  net_central = removed_c - consumer_c - constructor_c
  net_lo      = removed_lo - consumer_hi - constructor_hi * 1.3   (bookkeeping margin, MODEL s3 rule 2)
  net_hi      = removed_hi - consumer_lo - constructor_lo
usage: python3 pricing.py            (prints the full term table; writes out/pricing.json)
"""
import json

A = json.load(open("out/spi-x1-train.agg.json"))
FW = json.load(open("out/fwd-x1-train.agg.json"))       # forward constructor counts (comma, colon, commacolon)
S = A["scale"]
M_TR = A["m_train"]
NB = 117

# ---- removed shipped lane stages (MODEL s1; spelling low end = the i9 PMU readback bound 14.8, prices file) ----
REMOVED = {
    "arena": (9.8, 9.8, 9.8),
    "eliminate": (21.4, 18.2, 24.6),
    "seal": (10.8, 10.8, 10.8),
    "wiring": (20.42, 20.42, 20.42),
    "edited_length+tape": (4.0, 3.0, 5.0),
    "chase": (29.2, 29.2, 29.2),
    "spelling per-event": (31.5, 14.8, 31.5),
}
# queue pushes (~8-12) are NOT removed: the constructor needs the per-byte run order that the front's queues give;
# a run-record form of them is charged at +-4 around the same price (constructor term "front run records").


def tri_add(*ts):
    return tuple(sum(t[i] for t in ts) for i in range(3))


def tri_mul(cnt_m, price):  # cnt in millions x1, price ns -> ms
    return (cnt_m * price[0], cnt_m * price[1], cnt_m * price[2])


def hop_price(links_kib):
    if links_kib <= 256:
        return (0.85, 0.65, 1.10)   # L2-resident links: between VM 0.58-0.63 @256 KiB and i9 1.10 @442 KiB
    if links_kib <= 512:
        return (1.10, 0.98, 1.20)   # Open's own regime (442 KiB)
    return (1.20, 1.10, 1.40)


def price(tag):
    T = A["families"][tag]
    x = lambda k: T[k] * S / 1e6          # millions x1
    V, P, raw = x("V"), x("max_pieces"), x("raw_pieces")
    links_kib = T["V"] / NB * 4 / 1024
    cons = {
        "wiring (iota per piece)": (V * 0.214 + P * 8.65, V * 0.185 + P * 7.5, V * 0.214 + P * 9.22),
        "chase": tri_mul(V, hop_price(links_kib)),
        "edited_length+tape": tuple(v * T["V"] / M_TR for v in (4.0, 3.0, 5.0)),
        "spelling per-event": (x("vis_le16") * 0.61 + x("vis_le32") * 0.79 + x("vis_le64") * 1.03 + x("vis_gt64") * 9.6,
                               x("vis_le16") * 0.48 + x("vis_le32") * 0.66 + x("vis_le64") * 0.90 + x("vis_gt64") * 8.6,
                               x("vis_le16") * 0.61 + x("vis_le32") * 1.29 + x("vis_le64") * 1.53 + x("vis_gt64") * 14.11),
    }
    common = {
        "front run records (replaces queue pushes)": (0.0, -4.0, 4.0),
        "row->run index (n/16 samples + run scan)": (8.6, 5.0, 12.0),
        "final piece sort by X-rank": tri_mul(raw, (3.5, 2.85, 4.1)),
        "seal pieces (codes, dictionary entries)": tri_mul(P, (13.0, 8.65, 13.0)),
    }
    b1 = dict(common)
    b1.update({
        "BFS cells (origin-tracked)": tri_mul(x("cells"), (3.5, 2.85, 6.0)),
        "fragment table append": tri_mul(x("nfrag"), (1.0, 0.5, 1.5)),
        "dictionary materialisation (trie walk, Lambda B)": tri_mul(x("Lam_trie"), (1.1, 0.8, 1.5)),
    })
    ev = x("cells") - x("cells_jumped")
    b2 = dict(common)
    b2.update({
        "run forest targets (one run lookup per run)": tri_mul(x("r"), (2.85, 1.5, 4.45)),
        "path compression over single runs": tri_mul(x("runs_single"), (1.5, 1.0, 3.0)),
        "fast-forward events (non-jumped cells)": tri_mul(ev, (4.8, 3.5, 8.0)),
        "dictionary by segments (events) + bytes": (ev * 1.5 + x("Lam_trie") * 0.017, ev * 1.0 + x("Lam_trie") * 0.015,
                                                     ev * 3.0 + x("Lam_trie") * 0.017),
    })
    variants = {"B1-backward": b1, "B2-backward": b2}
    if tag in FW:
        F = FW[tag]
        fx = lambda k: F[k] * S / 1e6
        evf = fx("fwd_events") - fx("fwd_jumped")
        b1f = dict(common)
        b1f.update({
            "forward cells (psi-piece cut per cell)": tri_mul(fx("fwd_events"), (3.5, 2.85, 6.0)),
            "prefix-trie append": tri_mul(fx("trie_nodes"), (1.0, 0.5, 1.5)),
            "dictionary materialisation (trie walk, Lambda B)": tri_mul(x("Lam_trie"), (1.1, 0.8, 1.5)),
        })
        b2f = dict(common)
        b2f.update({
            "psi-piece forest targets (one lookup per run)": tri_mul(x("r"), (2.85, 1.5, 4.45)),
            "path compression over single psi pieces": tri_mul(fx("psi_pieces_single"), (1.5, 1.0, 3.0)),
            "fast-forward events (non-jumped cells)": tri_mul(evf, (4.8, 3.5, 8.0)),
            "dictionary by segments (events) + bytes": (evf * 1.5 + x("Lam_trie") * 0.017, evf * 1.0 + x("Lam_trie") * 0.015,
                                                         evf * 3.0 + x("Lam_trie") * 0.017),
        })
        variants.update({"B1-forward": b1f, "B2-forward": b2f})
    rem = tri_add(*REMOVED.values())
    con = tri_add(*cons.values())
    out = {}
    for name, ctor in variants.items():
        k = tri_add(*ctor.values())
        net = (rem[0] - con[0] - k[0], rem[1] - con[2] - 1.3 * k[2], rem[2] - con[1] - k[1])
        # break-even: what the constructor may cost at most (central)
        out[name] = dict(constructor=ctor, constructor_total=k, net=net, room=rem[0] - con[0])
    return dict(tag=tag, V_x1_M=V, pieces_x1_M=P, links_kib=links_kib, removed=rem, consumer=cons,
                consumer_total=con, bodies=out, events_B2_M=ev, cells_M=x("cells"), r_M=x("r"))


if __name__ == "__main__":
    res = {}
    for tag in A["families"]:
        R = price(tag)
        res[tag] = R
        print(f"\n===== {tag}: V {R['V_x1_M']:.2f} M x1, pieces {R['pieces_x1_M']:.3f} M, links {R['links_kib']:.0f} KiB/blk")
        print(f"  removed lane total  {R['removed'][0]:7.2f}  [{R['removed'][1]:.2f}, {R['removed'][2]:.2f}]")
        for k_, v in R["consumer"].items():
            print(f"  consumer {k_:42s} {v[0]:7.2f}  [{v[1]:.2f}, {v[2]:.2f}]")
        print(f"  consumer total      {R['consumer_total'][0]:7.2f}  [{R['consumer_total'][1]:.2f}, {R['consumer_total'][2]:.2f}]"
              f"   room for constructor (central) {R['bodies']['B1-backward']['room']:.2f}")
        for b in R["bodies"]:
            B_ = R["bodies"][b]
            for k_, v in B_["constructor"].items():
                print(f"  {b} ctor {k_:45s} {v[0]:7.2f}  [{v[1]:.2f}, {v[2]:.2f}]")
            k = B_["constructor_total"]
            n = B_["net"]
            print(f"  {b} constructor total {k[0]:7.2f}  [{k[1]:.2f}, {k[2]:.2f}]  ->  NET {n[0]:7.2f}  [{n[1]:.2f}, {n[2]:.2f}] x1 ms")
    print("\n===== best variant per body and class (central net, [lo, hi]) =====")
    for tag, R in res.items():
        for body in ("B1", "B2"):
            cand = {k: v for k, v in R["bodies"].items() if k.startswith(body)}
            k = max(cand, key=lambda q: cand[q]["net"][0])
            n = cand[k]["net"]; c = cand[k]["constructor_total"]
            print(f"  {tag:11s} {body}: {k:12s} constructor {c[0]:7.2f} [{c[1]:.2f}, {c[2]:.2f}]  "
                  f"net {n[0]:8.2f} [{n[1]:.2f}, {n[2]:.2f}]  room {cand[k]['room']:.2f}")
    json.dump(res, open("out/pricing.json", "w"), indent=1)
