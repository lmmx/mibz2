"""Paper proposals, no candidate code. Costs are explicit assumptions in ns per ×1 event."""
import csv
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
MODEL = HERE.parents[1] / "cost-map"
sys.path.insert(0, str(MODEL))
import plan  # noqa: E402

MODE = "10t_direct"
planner = plan.CostPlanner(build="default", release="0.5.35")
parked = planner.predict(plan.IdeaSpec(), MODE)
legacy = parked["stages"]
scale = 4.0 * parked["predicted"]["kappa_worker"]
base = 838_800_784 / 6.67e6
alpha = plan.COMPOSITION_OVERLAP_ALPHA
old_anchor = {"D": 128.744, "J": 128.7945}
prim = json.loads((MODEL / "results/i9-prices.json").read_text())["atlas_primitives"]


def ns(key):
    return prim[key]["ns_10t"]


def tsv(name):
    with (HERE / "results" / (name + ".tsv")).open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def total(name):
    last = tsv(name)[-1]
    assert last.pop("block") == "total"
    return {k: int(v) for k, v in last.items()}


stock = [r for r in tsv("stock") if int(r["captured"])]
R, H, Q = total("P1"), total("P2"), total("P3")
N = len(stock)
S, B, K, M, U = [sum(int(r[k]) for r in stock) for k in ("strips", "bands", "steps", "m", "nodes")]
assert (N, S, B, K, M, U) == (232, 754453, 826786, 2665413, 26368392, 1801548)
# Scale each observational rate on its own exposure. Do not look at held-out candidate costs.
s = lambda name: R[name] * S / R["strips"]
k = lambda name: R[name] * K / R["steps"]
b = lambda name: R[name] * B / R["bands"]
q = lambda name: Q[name] * B / Q["bands"]
T, G, I = k("tt"), s("G"), s("I")
Z = 256 * N
D = s("active_bytes")
E = ns("elim_step_l2_v6")
PUT = ns("put_inline_le16")
BYTE = ns("put_byte")
C = ns("elim_construct_strip") * 20.7 / 31.7
SEAL = ns("elim_seal_band")
LONG = ns("elim_seal_long_band")
WB = planner.band_ns
WR = (0.294 * M - WB * B) / M
BOTTOM = 741_000 / scale / 816_102  # do not add to seal again
L1, L2 = ns("rand_hop_l1_32k"), ns("rand_hop_l2_128k")
CHASE = ns("rand_hop_mlp_open_l2")
MISP = ns("branch_miss")
tick = 1.0 / planner.ghz_10t
issue = tick / 4
hot = ns("seq_read_l1l2_byte")
copy = 12 * .022  # hot copy, between two L2 passes and a cached short copy
# Query costs use a one-hop dependent probe and explicit counts.
probe = 0.55*L1 + 0.45*L2 + 3*issue
# Assume the depth ratio among live vs additional bytes follows P3's ceilings.
ext_probes = (q("cmp2") + q("cmp3")) * (q("qbound") / q("abound") - 1)
envelope_probes = (q("cmp2") + q("cmp3")) * (q("ebound") / q("abound") - 1)
# Existing code does two endpoint loads per J1-tested band and some pushes.
aa = {"test+reload": q("tested")*(9*issue+3*tick), "push": q("aa")*(11*issue+tick),
      "AA search": q("aa_cuts")*probe}
plain = dict(aa, plain_vector=M*.026 + q("lt4")*1.05 + q("ge8")*.45)
direct_q = {"extra J probes": ext_probes*probe, "chunk endpoints": q("chunks")*L2,
            "queue search": q("searched")*(10*L1+1.5*L2),
            "epoch and length": q("queues")*(3*tick+9*issue)}
# Physical spacing does not have a fresh J-specific calibration. Model J stress below.
items = {}


def put(name, title, ceiling, removed, costs, reason):
    def amount(v):
        return sum(v.values()) if isinstance(v, dict) else v
    hide = amount(ceiling)
    credit = amount(removed)
    debit = amount(costs)
    assert 0 <= credit <= hide+1.e-6 and name not in items and debit >= 0
    for group in (ceiling, removed, costs):
        assert not isinstance(group, dict) or all(t >= 0 for t in group.values())

    def save(x):
        return base - plan.apply_composition_overlap(base, base - x*scale*1e-6)[0]

    net = save(credit-debit)
    items[name] = dict(proposal=title, optimistic_ns=ceiling, removed_ns=removed, charged_ns=costs,
                       ceiling_ms=save(hide), free_unadjusted_ms=hide*scale*1e-6,
                       removed_core_ms=credit*1e-6, added_core_ms=debit*1e-6,
                       gain_ms=net, reference_ms=base-net, ref_GBs=838800784/1.e6/(base-net),
                       D_ms=old_anchor["D"]-net, J_ms=old_anchor["J"]-net,
                       adverse_ms=save(.8*credit-1.2*debit),
                       favourable_ms=save(1.2*credit-.8*debit), constraint=reason)


def offers():
    # Strip positions. Costs retained on both sides cancel.
    put("N1", "Borrow the front triples directly", S*12*.045, S*copy,
        {"view and dispatch": N*12*tick}, "Only a short hot copy dies")
    put("N2", "Pack absolute rank and id into one scatter word", S*8*.045, S*8*.022,
        {"range guard and shift": S*4*issue, "fallback guard": N*8*tick},
        "18+14 only on bounded blocks and the traversal remains")
    put("N3", "Scatter into unbuilt gap nodes", S*C*.42, S*1.00,
        {"overlap cursor": S*10*issue, "strided rank read": S*.67, "slack": S*.15},
        "Alias proof or disjoint slots, still needs an image read")
    put("N4", "One scan with per-byte contiguous I slots", S*C*.53,
        {"copy": S*copy, "image stage": S*(.48*C-copy)},
        {"byte state": S*(8*issue+tick), "patch previous S": S*(4*issue+tick),
         "gap links": I*(9*issue+tick), "seams": D*14.0, "prefix": Z*2.2,
         "inert slot stores": (3*S+2*N-U)*.40, "conflicts": S*.21},
        "Join first and last occurrences including empty bytes")
    put("N5", "Interleave freshly discovered I with G and S", S*C*.53, S*C*.48,
        {"byte state": S*.72, "delayed A": (S+G)*.66, "S splice": S*.53,
         "stitch I twice": I*1.17, "closures": D*19.0+Z*2, "displaced seal": T*.32},
        "Dense slots, but both chains now need patching")
    put("N6", "Fixed image pairs with an implicit previous S", S*C*.53, S*C*.48,
        {"image pair": S*.84, "new domain patch": (S+G)*.61, "terminal chain": I*.86,
         "seams": D*16+Z*2, "unused slots": (3*S+2*N-U)*.40, "domain scatter": S*.72},
        "S address from k, reciprocal domain adjacency loses locality")
    put("N7", "Per-byte runlets with explicit queue seams", S*C*.53, S*C*.44,
        {"runlet work": S*(22*issue+3*tick), "extra nodes": Z*2.4,
         "extra steps and seal": Z*.65*(2*E+SEAL), "fixup": D*6.0},
        "Extra splits change tape and dictionary limits")
    put("N8", "Derive retained byte cuts by searching starts", S*.72, S*.36,
        {"binary search": Z*11*(L1+2*issue), "extra prefix": S*2*issue},
        "Replaces one comparison per strip by up to 256 searches")
    put("N9", "Carry per-byte predecessor at front emission", S*C*.55, S*C*.42,
        {"front updates": S*1.65, "fix offsets": S*1.12, "next links": I*.80,
         "seams": D*12, "front pressure": M*.022},
        "Would touch unsafe front code and still needs global prefixes")
    # Contact geometry. Existing pure-strip and contact STOPs are comparators only.
    put("E1", "Bypass a strip bracketed by two gaps", s("leaf")*(C+2*E+SEAL), s("leaf")*(.75*C+E),
        {"free-order test": S*3*issue, "map leaf": s("leaf")*4.0},
        "P1 leaf miss even with cheap discovery")
    put("E2", "One-sided strip wholly inside an opposite gap",
        (s("domain_in_I")+s("image_in_G"))*(C+E),
        (s("domain_in_I")+s("image_in_G"))*(.55*C+E),
        {"overlap search": S*1.32, "one endpoint": (s("domain_in_I")+s("image_in_G"))*2.3},
        "Requires cross-order discovery")
    put("E3", "Bypass an immediately consumed product", k("immediate")*E,
        k("immediate")*E*.75, {"test": K*issue, "handoff": k("immediate")*.50},
        "P1 miss and immediate read aliases")
    put("E4", "Defer intact G to the next queue", s("G_in_I")*(E+C/2+SEAL*.48),
        s("G_in_I")*(E*.65+C/3+SEAL*.30),
        {"gap merge": (G+I)*3.2, "remember": s("G_in_I")*1.40, "place": B*.37},
        "Existing gap merge lost even on all G∩I")
    put("E5", "Reflect the active and terminal axes", T*BOTTOM+k("B_wins")*1.2,
        T*BOTTOM, {"new steps": (H["Lsteps"]-H["Rsteps"])*K/H["Rsteps"]*E,
         "new joins": (H["Lput"]-H["Rput"])*K/H["Rsteps"]*PUT,
         "new bytes": (H["Lput_bytes"]-H["Rput_bytes"])*K/H["Rsteps"]*BYTE,
         "one retry per 117": K/117*(E+PUT*.62)}, "P2 stopped, one overflow in training")
    put("E6", "Send each terminal result to a sparse rank slot",
        T*(BOTTOM+4.0), T*(BOTTOM+1.5),
        {"tag and coordinates": K*1.21, "random slot": T*(.6*L2),
         "consume pointer": T*L1, "first growth": M*.014},
        "Supply order by an m-sized map, then gather")
    put("E7", "Two direct arrivals with a carried B destination",
        {"builder": S*C, "links": K*E, "bottom": T*BOTTOM},
        {"builder": S*C, "links": K*E, "bottom": T*BOTTOM},
        {"A and B initial slots": S*6.70, "seams": D*12.0+Z*1.25,
         "two arrivals and splits": K*3.45, "terminal A orientation": k("B_wins")*.97,
         "safe BM8 and cold calls": k("put_small")*.44+(k("put")-k("put_small"))*1.40,
         "second line and bounds": K*.35, "growth and correction": S*.25},
        "Avoid owner selection, extra 16-byte store on every proper contact")
    put("E8", "Two arrival names with a short B reference",
        S*C + K*E + T*BOTTOM, S*C + K*E + T*BOTTOM,
        {"setup": S*6.2+Z*1.4+D*11, "slot updates": K*3.40,
         "dependent A load": (k("A_wins")+k("equal"))*(.6*L1+.4*L2),
         "orientation": k("B_wins")*.97, "safe joins": k("put")*.65},
        "Restores a dependency from the bottom to the top record")
    put("E9", "Directly carry the terminal destination only",
        T*BOTTOM, T*BOTTOM, {"tag handling": K*.38, "terminal update": k("G_split")*1.65,
        "stitch": G*.5}, "Known isolated bound at most 0.741 ms without attenuation")
    put("E10", "Never publish both-terminal contacts in the active arena",
        T*(E+BOTTOM+3.0), T*(E*.60+BOTTOM+1.5),
        {"tag both": K*.98, "byte lookup": T*3.2, "restore order": T*3.54},
        "Extra top-byte cuts and order restoration dominate")
    # Seal, wire and edit. No credit for the premise that all literal bands merge.
    full_wire = WB*B + M*WR
    # Even a perfect join must load ranks and deposit links.
    free_wire = full_wire - .08*M
    put("S1", "Seal directly to edges with stock AA collection",
        B*(2.8+WB), B*2.3,
        {"loop pressure": B*1.30, "disjoint arena": S*.90, "direct end tests": B*.40,
         "code overflow path": N*20*tick},
        "No post-wire space aliasing, but leaves AA and a branch in the seal loop")
    put("S2", "Store commands at final arena slots for wiring",
        B*3.1, B*2.20, {"revisit nodes": T*L2, "extra byte cuts": (B-T)*5.,
        "cold loop": B*.68, "separate edges": S*.70},
        "Still rereads the surviving list")
    put("S3", "Delay literal runs until the next nonliteral band",
        b("literal_bands")*(.65*SEAL+WB), b("literal_bands")*.27*(.45*SEAL+WB),
        {"test and cursor": B*1.45, "deferred flush": b("literal_bands")*.73*1.7},
        "Real adjacent literal coalescing lost on the wire path")
    put("S4", "Use the raw long reference and final byte as key",
        b("long_bands")*LONG, b("long_bands")*.0107*LONG,
        {"lookup": b("long_bands")*1.85, "separate reference": b("long_bands")*.86},
        "Prior census finds 1.07% repeated references")
    put("W1", "Search the existing ordered Band slices for J3",
        free_wire, plain,
        {"extra J probes": ext_probes*probe, "band lower bounds": q("searched")*(7.5*L2+2*L1),
         "span decode": (q("searched")+q("bands_hit"))*1.36, "cursor conversion": Z*2*issue,
         "endpoint cold lines": q("searched")*5.0},
        "Still seals and rereads Band, removes every AA sighting")
    put("W2", "Search the original queue for J3 after plain wiring",
        free_wire, plain, direct_q, "No per-band edit test, still materialises Band")
    put("W3", "Join seal to the queue and use it again for J3",
        B*2.8 + 2*sum(aa.values()), dict(aa, band_write_and_dispatch=B*2.55),
        dict(direct_q, in_loop_state=B*.91, disjoint_arena=S*.53, setup=N*256*3*tick,
             rollback=N*28*tick, conflicts=B*.32),
        "Remove Band, its replay and AA, keep the portable filler")
    put("W4", "AA envelope based on first and last wired ranks", sum(aa.values()), aa,
        {"extra J probes": envelope_probes*probe, "envelope": q("j1")*(2*L2+3*issue),
         "search band": q("searched")*8.5*L2, "keep endpoints": B*.56},
        "Less probe work but still wired rank loads")
    put("W5", "Group AA tests by native 1008-rank chunk",
        sum(aa.values()), {"test": aa["test+reload"]*.84},
        {"chunk endpoint": q("chunks")*2*L2, "band crosses": B*.73, "exit handling": q("aa")*1.51},
        "Stays on the SSE2 path and still pays boundary checks")
    put("W6", "Infer J2 or J3 bounds by LF at each bucket cut",
        sum(aa.values())+(q("cmp2")+q("cmp3"))*probe, aa,
        {"thick rank prefix": S*1.1, "search predecessors": q("j1")*4*8*L2,
         "thin samples": q("chunks")*7., "emit y": q("searched")*10*L1},
        "Requires raw and retained order statistics")
    put("W7", "Give each sealed band a queue offset in rank units",
        B*(WB+1.45), B*(1.15+WB*.37),
        {"descriptor": B*1.11, "epoch crossing": B*.78, "address tables": q("chunks")*8.5,
         "scatter reads": B*.88}, "Adds random addressing for no row saving")
    put("W8", "Assign bands a destination index at bottom retirement",
        B*(WB+1.45), B*(.95+WB*.34),
        {"rank": T*.61, "scatter and re-split": B*2.4, "source lookup": B*1.36},
        "Extra permutation and byte cut repair")
    put("V1", "Use a boundary as the chase start when it is already known",
        M*.08*CHASE, 12*N*CHASE, {"record and compare": 12*N*3.5, "anchor protection": B*.14},
        "There are only twelve initial positions per capture")
    put("V2", "Consume neighbouring band descriptors in one chase issue",
        M*CHASE*.5, k("GI_rows")*.06*CHASE,
        {"guard": M*3*issue, "eligibility map": B*2.5, "seams": B*1.10},
        "Byte and link adjacency are different, grants six percent of literals")
    put("V3", "Use a terminal translation directly for the next command",
        k("GI_rows")*CHASE, k("GI_rows")*.10*CHASE,
        {"prove both positions": M*.42, "rank range guard": M*.18, "page ends": B*.62},
        "Grants ten percent of literal visits without paying a second row traversal")


def main(out):
    offers()
    render(out)


def render(out):
    out.mkdir(parents=True, exist_ok=False)
    prices = {"S": S, "G": G, "I": I, "U": U, "K": K, "B": B, "T": T, "M": M, "N": N,
              "C": C, "BOTTOM": BOTTOM, "E": E, "WB": WB, "WR": WR, "SEAL": SEAL,
              "middle_fixed_ns_per_S": C+SEAL*B/S, "with_wire_band": C+(SEAL+WB)*B/S,
              "blanket_eraser_core_ms": (C*S+K*E+k("put")*PUT+k("put_bytes")*BYTE+B*SEAL
                    + b("long_bands")*LONG+B*WB+M*(WR+CHASE))*1e-6,
              "alpha": alpha, "scale": scale, "anchor": base, "old": old_anchor, "probe": probe,
              "extras": ext_probes, "prior_planner": parked["predicted"]["wall_ms"]}
    assert len(items) >= 20
    print({k: round(v, 4) for k, v in prices.items() if isinstance(v, (int,float))})
    (out/"ledger.json").write_text(json.dumps(dict(inputs=prices,items=items), indent=2)+"\n")
    with (out/"prices.md").open("w") as f:
        print("# Prices on the direct route\n", file=f)
        print("Positive net values mean projected time saved. Free and net are ×4 wall-ms. "
              "Removed and added are ×1 core-ms. Sensitivity stresses removed and added "
              "costs by 20% in opposite directions. The final column applies the central "
              "change to 125.757 ms. All are paper estimates.\n", file=f)
        print("| ID | Proposal | Free | Removed | Added | Net | Sensitivity | New ms |", file=f)
        print("|---|---|---:|---:|---:|---:|---:|---:|", file=f)
        for label, v in sorted(items.items(), key=lambda kv: -kv[1]["gain_ms"]):
            print(f'| {label} | {v["proposal"]} | {v["ceiling_ms"]:.3f} | '
                  f'{v["removed_core_ms"]:.3f} | {v["added_core_ms"]:.3f} | '
                  f'{v["gain_ms"]:+.3f} | {v["adverse_ms"]:+.3f} to {v["favourable_ms"]:+.3f} | '
                  f'{v["reference_ms"]:.3f} |', file=f)
    with (out/"rank.tsv").open("w") as f:
        cols = ["ceiling_ms", "free_unadjusted_ms", "removed_core_ms", "added_core_ms",
                "gain_ms", "reference_ms", "ref_GBs", "D_ms", "J_ms", "adverse_ms", "favourable_ms"]
        print("key", *cols, "proposal", "constraint", file=f, sep="\t")
        for label, data in sorted(items.items(), key=lambda kv: -kv[1]["gain_ms"]):
            print(label, *(f'{data[x]:.6f}' for x in cols), data["proposal"], data["constraint"],
                  sep="\t", file=f)
            print(f'{label:>3} {data["ceiling_ms"]:6.3f} {data["gain_ms"]:7.3f} {data["proposal"]}')


if __name__ == "__main__":
    main(Path(sys.argv[1]))
