"""F3 paper costs. No candidate decoder, timer, or held-out data."""
import csv
import io
import json

from prices import Ledger, R, SHAPES, calibration

TRAIN = json.loads((R / "train.json").read_text())
CAR = json.loads((R / "capacity.json").read_text())
X = TRAIN["all"]
C = {int(k): q for k, q in TRAIN["cut"].items()}
A = CAR["all"]


def cut_bounds(cut):
    return CAR["actions"][f"{cut}..16384"]


def book(b):
    p, offer = b.rates, b.price
    u, c = p["issue"], p["clk"]
    inline, order, copy = p["short"], p["ordering"], p["copy"]
    F, T = p["crc"], p["ticket"]
    x, cuts = X, C
    v, l, bts = x["visits"], x["long"], x["output"]
    s, f, sf = v-l, x["fast_long"], x["fast_short"]
    words, bands, pages, tiles = x["dict_codes"], A["bands"], x["pages"], x["tiles"]
    window, visits, longs = x["scan_windows"], x["scan_long"], x["dict_long"]
    h, z = p["hot"], p["zero"]
    guard = 2 * c * f
    loop = p["length"] * f
    lookup = u * s
    # Short book controls. Treat dispatch comparisons as differences, not
    # absolute credit. The price of locating a fact is part of the paper.
    offer("S01", "Class bits on sealed bands", {"dependency": l*p["l1"]},
          {"observed flag saving": max(-p["flag"], 0)*v},
          {"flag premium": max(p["flag"], 0)*v, "producer": 2*u*bands,
           "reserve and restore": 8*u*x["edit_words"]}, "layout",
          "A flag removes a dependent test. The matched D flag unit got slower.")
    fit = CAR["capacities"]["9+5_bytes"]/bts
    mirror = 16384*16
    offer("S02", "Ordinal within a width bucket", {"width lookup": fit*lookup, "delay": fit*l*p["l1"]},
          {"width issue": fit*lookup, "earlier dispatch": fit*0.25*l*p["l1"]},
          {"allocate ordinal": words*p["cursor"], "alias during wire": 2*u*bands,
           "populate mirror": words*16*copy, "initialize 10 first users": 10*mirror*z,
           "literal locality": fit*s*0.2*c, "offset checks": fit*3*u*l,
           "unsupported rollback": (1-fit)*bands*p["width_sum"]}, "footprint",
          "Five width bits carry 0..16 directly. Pay sparse slots and the full fallback.")
    fit = CAR["capacities"]["dense4_bytes"]/bts
    offer("S03", "Dense slot offset with four width bits", {"width issue": fit*lookup},
          {"removed load": fit*lookup},
          {"mask offset": fit*u*s, "build token": 3*u*bands,
           "escape 16 and zero": A["short_escape_visits"]*p["long"],
           "late overflow": (1-fit)*x["edit_words"]*3*u}, "capacity",
          "In-place masking costs the issue slot that the load saved.")
    offer("S04", "Fold 16-byte short payload plus width", {"width issue": lookup},
          {"overlap width and payload": 0.5*lookup},
          {"slot pack": words*2*u, "move to GPR": s*c/3,
           "short escape": A["short_escape_visits"]*p["long"]}, "dependency",
          "The last-byte width extends the store-address dependency through the loaded slot.")
    offer("S05", "Group classifier on four u16 codes", {"all ordering": order*l},
          {"half ordering": 0.5*order*l},
          {"mask and advance": (v/4)*6*u, "uncommon group": l*5*u,
           "variable exits": 0.4*l*p["miss"], "tag per band": 2*u*bands}, "branch",
          "Block over a four-code stop mask. Every nonempty mask needs an exit.")
    offer("S06", "Exact prefix bound for a page", {"LONG guards": guard},
          {"LONG guards": guard}, {"page summary": v*p["width_sum"],
                                     "use": pages*c, "recover edits": x["edit_words"]*c}, "producer",
          "Reducing widths in a second pass costs more than all limits.")
    offer("S07", "Peel exact multiples of 64", {"duplicate store": x["exact_multiple64"]*p["copy64"]},
          {"duplicate store": x["exact_multiple64"]*p["copy64"]},
          {"adjusted loop exit": u*cuts[65]["visits"]}, "tiny",
          "Strict inequality removes repeated final groups only at exact multiples.")
    offer("S08", "Rounded two-vector prefix", {"overlap copy": p["overlap"]*f},
          {"hot copy difference": -p["rounded"]*f},
          {"new limit": 2*u*f, "source pad": 63*z*x["blocks"]}, "layout",
          "Forward 32-byte rounding needs a tested source and destination guard.")
    offer("S09", "One fixed 128-byte LONG prefix", {"length and limit": loop+guard},
          {"smaller exit mix": 0.2*loop, "fewer bounds": guard},
          {"wide moves": (f-cuts[65]["fast"])*2*c,
           "near-end check": pages*2*u, "source pad": 111*z*x["blocks"],
           "short check": sf*0.2*c, "descriptor": longs*4*u}, "splits",
          "Keep the first four moves regular and pay for the wider overlapping stores.")
    offer("S10", "Lane queue of deferred LONG bodies", {"ordering": l*order},
          {"ordering": 0.70*l*order},
          {"reserve a hole": v*3*u, "queue push": l*(T+16*h),
           "second destination load": l*p["l1"], "variable copy": l*3*u}, "producer",
          "The first pass must remember holes even when the second pass is perfectly sorted.")
    offer("S11", "Catalogue of immediate LONG successors", {"adjacent order": x["long_before_long"]*order},
          {"eligible adjacency": x["long_before_long"]*0.7*order},
          {"test next at LONG": l*4*u, "successor table": words*4*u,
           "unpredictable hit": 0.3*l*p["miss"], "fallback": pages*2*u}, "branch",
          "Optimistically fold seven in ten adjacent successors. No rescan credited.")
    offer("S12", "Carry a literal after the LONG", {"literal": x["long_before_literal"]*inline},
          {"literal": x["long_before_literal"]*inline},
          {"peek and compare": l*3*u, "class change": 0.15*l*p["miss"],
           "store escaped byte": x["long_before_literal"]*2*u}, "coverage",
          "The successor is a literal in under one third of LONG exits.")
    offer("S13", "Contract just the LONG edges", {"one removed visit": x["long_before_long"]*p["long"]},
          {"disjoint pairs": x["long_before_long"]*0.65*p["long"]},
          {"successor reads": l*p["hop2"], "splice and remap": l*8*u,
           "validation": v*u, "new seals": longs*12*u}, "permutation",
          "Even a selective remap must preserve cycle length, anchors and refusal.")
    offer("S14", "Terminal-page exact copy specialization", {"all checked": x["checked"]*inline +
                                                                  (l-f)*p["long"]},
          {"half checked": 0.5*x["checked"]*inline + (l-f)*p["length"]},
          {"preflight": pages*2*u, "make room": 256*16*z*x["blocks"],
           "copy back": x["blocks"]*2048*copy}, "tiny",
          "Protect a local landing pad for the one page that cannot overstore.")

    # Scan at seal. 17 scalar operations per 16-byte window is an upper
    # prior from the SWAR expression, no data-dependent savings inferred.
    scan = 17*u*window
    suffix = 5*u*visits
    offer("R01", "Propagate quartet summaries at every concatenation",
          {"interior scan": scan, "suffix": suffix}, {"interior scan": scan, "suffix": suffix},
          {"at least once per live node": (words-256*x["blocks"])*9*u,
           "boundary checks": bands*7*u, "spill state": bands*8*h}, "producer",
          "Even the surviving joins need prefix, suffix and crossing tests. Dead joins are free here.")
    offer("R02", "Negative certificate from thick self transitions", {"interior scan": scan},
          {"skip four fifths": 0.80*scan},
          {"four sorted interval probes": bands*4*p["cursor"], "test": longs*3*u}, "induction",
          "Only four equal thick steps can hide a wholly internal quartet.")
    offer("R03", "Test for quartets while sealing the copy", {"interior scan": scan},
          {"interior scan": scan},
          {"combined SWAR": 12*u*window, "two copy ends": longs*6*u}, "small",
          "Check each 13-byte advance during dictionary copy. Keep the original suffix.")
    offer("R04", "Record exact internal count positions", {"recheck": 30611*4*u},
          {"recheck": 30611*4*u}, {"materialize offsets": 189*8*u,
                                    "carry masks": window*u, "checked list": A["edits"]*2*u}, "rare",
          "Even removing every interior recheck saves little.")
    offer("R05", "Original-word CRC plus edits", {"edit rescan": A["new_edited_payload"]*F},
          {"edit rescan": A["new_edited_payload"]*F},
          {"correction": A["edits"]*(p["l1"]+10*c),
           "two partial gaps": A["edits"]*128*F, "lookup": longs*u}, "rare",
          "An edit-specific correction reaches well under one percent of output.")

    scalar = 0.40  # ns/B, below the prior 0.93 on a VM, explicit i9 hypothesis
    step = 64*F
    tail = x["crc_tail"]
    def build(q):
        return {
            "inspect final dictionary": words*2*u,
            "wide body": (q["entry_bytes"]-q["entry_tail"])*F,
            "scalar seed and tail": q["entry_tail"]*scalar,
            "entry setup and inverse": q["entries"]*12.0,
        }

    q = cuts[129]
    cost = build(cut_bounds(129))
    fee = q["visits"]*(T+16*h)
    offer("C01", "Close the register at every large word", {"word CRC": q["bytes"]*F},
          {"word CRC": q["bytes"]*F},
          {**cost, "scalar premium": (q["tile_scalar_bytes"]-tail)*(scalar-F),
           "GF join": q["visits"]*14.7, "record": fee}, "fragmentation",
          "The 129-byte cutoff still creates 14.36 MB of scalar tail.")
    alt = cuts[257]
    offer("C02", "Byte-table jump at a 257-byte cutoff", {"word CRC": alt["bytes"]*F},
          {"word CRC": alt["bytes"]*F},
          {**build(cut_bounds(257)), "tail premium": (alt["tile_scalar_bytes"]-tail)*(scalar-F),
           "four tables": alt["visits"]*(p["hop2"]+6*u),
           "mark and branch": alt["visits"]*(T+16*h)+l*u}, "fragmentation",
          "One table per state byte still needs the collapsed incoming state.")
    offer("C03", "Preserve a tail across ordinary CRC calls", {"scalar tail": tail*scalar},
          {"tail less last block": (tail-64*x["blocks"])*(scalar-F)},
          {"partial vector": tiles*step, "carry and test": tiles*9*u}, "tiny",
          "Remove the tile collapse and leave the last one per block.")
    offer("C04", "Whole 64-byte groups in a phase cache",
          {"aligned groups": q["aligned64"]*step},
          {"repeat bytes": (q["bytes"]-q["phase64_bytes"])*F},
          {"hash lookup": q["visits"]*p["hop2"], "build": q["phase64_bytes"]*F,
           "seams": q["visits"]*step, "mark": fee}, "phase",
          "Post-edit block phase reuse gives too few hits to build all phases on first sight.")
    offer("C05", "All suffix residues for unmasked jumps",
          {"word CRC": q["bytes"]*F}, {"word CRC": q["bytes"]*F},
          {**cost, "64 inverse recurrences": 63*q["codes"]*(p["l1"]+4*u),
           "phase lookup": q["visits"]*p["hop2"], "phase stores": 256*q["codes"]*copy,
           "one folded jump": q["visits"]*step, "loop exits": q["visits"]*p["miss"]*0.55,
           "mark": fee}, "phase",
          "Precompute all 64 word prefixes and read a full overlapping gap vector.")
    offer("C06", "Word-by-word suffix powers", {"entire CRC": bts*F},
          {"entire CRC": bts*F},
          {"one product": v*c, "one hot power and offset": v*(2*c+3*u),
           "seal and edit": (A["raw_dict_bytes"]+A["edited_dict_bytes"])*F}, "volume",
          "Pay even for literal words. A single multiply per code leaves little.")
    offer("C07", "Issue a CRC vector beside each payload store", {"entire CRC": bts*F},
          {"readback only": bts*h},
          {"align across codes": v*4*u, "residual mask": l*4*u,
           "tile transitions": pages*3*u}, "dependency",
          "The carry must absorb short outputs of varying length. All fold arithmetic remains.")
    offer("C08", "Two-lane variable-length streaming register",
          {"word CRC": q["bytes"]*F}, {"word CRC": q["bytes"]*F},
          {**cost, "reduced ILP": q["tile_bytes"]*F*0.6,
           "two-lane shift": q["visits"]*0.5*step, "mask": q["tile_count"]*7*u,
           "one cold power": q["visits"]*p["l1"], "loop exits": q["visits"]*0.55*p["miss"],
           "mark": fee}, "chain",
          "PCLMUL latency leaves less overlap with two dependent lanes.")
    offer("C09", "One jump per adjacent LONG run",
          {"LONG CRC": x["long_bytes"]*F},
          {"LONG CRC": x["long_bytes"]*F},
          {"each extension": (l-x["runs"])*14.7, "run head": x["runs"]*step,
           "summaries": cuts[17]["code_bytes"]*F, "mark": x["runs"]*(T+16*h),
           "seam": x["runs"]*8*u}, "chain",
          "Composing actions before the jump recreates per-piece serial joins.")
    return b

def joint(b, key, cut, mode, name, remark, data=TRAIN, cap=CAR, ordinal=False):
    """Use the same speller debits and prices for the joint hypotheses."""
    x = data["all"]
    y = data["cut"][str(cut)]
    ca = cap["actions"][f"{cut}..16384"]
    p = b.rates
    u, c, f = p["issue"], p["clk"], p["crc"]
    s, n, hot = x["fast_short"], x["fast_long"], p["hot"]
    t, a = x["tiles"], y["visits"]
    step = 64*f
    # Baseline F already includes amortized tile collapse. Charge every new
    # tile jump and preserve the same number of final scalar reductions.
    ordinary = (x["crc_steps"] - y["tile_full64"]) * step
    limit = 2*c*n
    le64 = n - data["cut"]["65"]["fast"]
    if cut == 65:
        width = -0.5*p["rounded"]*n
        premium = 0
    else:
        width = p["length"]*n*0.20
        premium = le64*2*c
    free = {"CRC and seams": max(ordinary, f*y["bytes"]), "page guards": limit,
            "length decisions and tails": p["length"]*n}
    remove = {"narrower guard": limit, "shared copy threshold": width}
    add = {
        "short bound premium": 0.20*c*s,
        "wider moves": premium,
        "dictionary inspect": 2*u*x["dict_codes"],
        "descriptor schedule": 4*u*x["dict_long"],
        "tape pad": (63 if cut == 65 else 111)*p["zero"]*x["blocks"],
        "page preflight": 2*u*x["pages"],
        "exact final escapes": (x["long"]-n)*4*u,
        "wide dictionary fold": (ca["entry_bytes"]-ca["entry_tail"])*f,
        "scalar dictionary tails": ca["entry_tail"]*0.40,
        "word seed, inverse, store": ca["entries"]*12,
        "tile initialization": t*(16*u+64*hot),
        "work array and static cold cost": (8192*x["blocks"]+2*65536)*p["zero"],
        "marker write and read": a*(p["ticket"]+16*hot),
        "irregular gap loops": 0.55*p["miss"]*a,
        "marker and gap bounds": 9*u*a,
    }
    if cut > 129:
        # Hold the 128-byte copy threshold. The separate large-word choice
        # cannot be absorbed into its exit.
        add["independent new test"] = data["cut"]["129"]["visits"]*(2*u+0.35*p["miss"])
    if ordinal:
        ratio = cap["capacities"]["9+5_bytes"]/x["output"]
        free["short load"] = s*u
        remove["short load"] = s*u
        add.update({"mirror and reverse map": x["dict_codes"]*(p["cursor"]+18*p["copy"]),
                    "new band code": 2*u*cap["all"]["bands"],
                    "initial mirror": 10*16384*16*p["zero"],
                    "mask new ID": s*u, "late escape rollback": (1-ratio)*s*2*u})
    if mode == "weighted":
        # Weighted relative to an epoch. Start a new epoch before signed
        # power coverage ends. Every partial vector and every reset costs.
        remove["word CRC"] = y["bytes"]*f
        add.update({
            "irregular powers": (y["tile_full16"]+y["tile_partial16"])*(c+8*hot),
            "partial-vector padding": (16*(y["tile_full16"]+y["tile_partial16"])-y["tile_bytes"])*f,
            "mask and end": y["tile_partial16"]*6*u,
            "one weighted word": a*(2*c+6*u),
            "epoch guard": y["tile_count"]*2*u,
            "epoch reduction": (t+x["output"]/4096)*8*c,
        })
    else:
        remove["retired full steps"] = ordinary
        add.update({"one jump incl mask loads": (a+t)*step,
                    "mask, operand and position": (a+t)*12*u,
                    "power address and wait": a*p["l1"]})
        if mode == "inline":
            del add["marker write and read"]
            add["cross-call accumulators"] = a*(64*2*hot+9*c)
            add["live registers on all shorts"] = 0.16*c*s
        if mode == "after":
            add["post-jump word multiplication"] = a*(p["l1"]+c+3*u)
            add["keep both powers"] = t*2*c
        if mode == "paired":
            # Strip-mining two adjacent selected words is nonlinear. Even
            # non-overlapping pairs cannot exceed the adjacency count.
            remove["coalesced bodies"] = 0.5*y["adjacent"]*step
            free["possible coalescing"] = y["adjacent"]*step
            add["test adjacency"] = a*2*u
            add["compose neighbours"] = y["adjacent"]*(7*c+5*u)
    if ordinal:
        remove = {k: v*ratio for k, v in remove.items()}
    b.price(key, name, free, remove, add, "features" if mode != "weighted" else "power table",
            remark)
    return b


def proposals(layout):
    b = book(Ledger(X["output"], layout))
    joint(b, "J65", 65, "four", "Two moves then a four-lane jump",
          "Pay one inverse action on every 65+ visit, including adjacent hits.")
    joint(b, "J129", 129, "four", "Four moves then a four-lane jump",
          "One prepared inverse seed, gap suffix mask, no collapse at a hit.")
    joint(b, "J257", 257, "four", "Defer the jump to the third 128 bytes",
          "Higher mass per hit, separate class test at the 128-byte exit.")
    joint(b, "I129", 129, "inline", "Consume jumps directly inside spelling",
          "Save the ticket, keep four more registers live across mixed stores.")
    joint(b, "P129", 129, "after", "Apply word residue after advancing",
          "Store a normal zero-state residue, shift it across the following seam.")
    joint(b, "W65", 65, "weighted", "Position-weighted gaps with 65+ omissions",
          "Weight gap vectors and omitted words in epochs, one masked vector per gap.")
    joint(b, "W129", 129, "weighted", "Position-weighted gaps with 129+ omissions",
          "Fewer seams, more table reads. Full gap vectors also need powers.")
    joint(b, "O129", 129, "four", "Ordinal short dictionary with jump escapes",
          "Remove short width reads too. Pay reverse lookup and sparse slots.", ordinal=True)
    joint(b, "A129", 129, "paired", "Compose consecutive jumps in advance",
          "No pair cache. Combine adjacent actions before folding gap groups.")
    return b.entries


def ranking(entries):
    rows = []
    for tag, d in entries["D"].items():
        j = entries["J"][tag]
        row = dict(tag=tag, name=d["name"], free_D=d["free_ms"], free_J=j["free_ms"])
        for code, item in (("D", d), ("J", j)):
            row[f"remove_{code}"] = item["cost"]["removed"]
            row[f"add_{code}"] = item["cost"]["added"]
            row[f"wall_{code}"] = item["wall_ms"]
            row[f"save_{code}"] = item["saved_ms"]
            row[f"stress_{code}"] = item["stress_ms"]
        row["worse"] = min(d["saved_ms"], j["saved_ms"])
        row["eligible"] = row["worse"] > 0 and min(row["free_D"], row["free_J"]) >= 1
        row["risk"] = d["risk"]
        row["reason"] = d["note"]
        rows.append(row)
    return sorted(rows, key=lambda r: -r["worse"])


def main():
    entries = {k: proposals(k) for k in SHAPES}
    records = ranking(entries)
    assert len(records) == 37
    for e in entries.values():
        assert "mirror and reverse map" in e["O129"]["added"]
        assert "mirror and reverse map" not in e["J129"]["added"]
        assert len({(r["cost"]["removed"], r["cost"]["added"]) for r in e.values()}) == len(e)
    stream = io.StringIO()
    w = csv.DictWriter(stream, fieldnames=records[0].keys(), delimiter="\t", lineterminator="\n")
    w.writeheader()
    for r in records:
        w.writerow({k: f"{v:.8f}" if isinstance(v, float) else v for k, v in r.items()})
        print(f'{r["tag"]:5} {r["free_D"]:7.3f} {r["remove_D"]:7.3f} {r["add_D"]:7.3f} '
              f'{r["save_D"]:7.3f} {r["save_J"]:7.3f} {r["stress_D"]:7.3f} {r["eligible"]!s:5}')
    (R/"ranking.tsv").write_text(stream.getvalue())
    (R/"ledger.json").write_text(json.dumps(
        dict(calibration=calibration(), entries=entries), indent=2, sort_keys=True)+"\n")


if __name__ == "__main__":
    main()
