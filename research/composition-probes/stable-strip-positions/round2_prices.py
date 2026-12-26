"""Second paper set. Training geometry, normalized to one Wikidata file."""
import json
from pathlib import Path
import sys

import prices as p

ROOT = Path(__file__).resolve().parent
S, C, K, B, N = p.S, p.C, p.K, p.B, p.N
tick, issue, bad = p.tick, p.issue, p.MISP
copy = 12*.022
q = {r["rule"]:r for lab in ("P5", "P7") for r in p.tsv(lab+"/prices")}
ref = q["stock"]
a = S/int(ref["strips"])
setup = C-copy
# Gross ceilings grant the average seal per band. The bottom component
# is separated first. Price only the remaining *literal* cost, no LONG.
literal = 3.25
bottom = p.BOTTOM
scale_terminal = K/int(ref["steps"])
tariff = 16_384*.022*N
spans = {}
for mode,r in q.items():
    def delta(name):
        return int(ref[name])-int(r[name])
    h = int(r["hits"])*a
    nodes = delta("nodes")*p.U/int(ref["nodes"])
    bands = delta("bands")*B/int(ref["bands"])
    pay = {"contacts":delta("steps")*scale_terminal*p.E,
           "joins":delta("put")*scale_terminal*p.PUT,
           "payload":delta("put_bytes")*scale_terminal*p.BYTE,
           "bottom":delta("tt")*scale_terminal*bottom,
           "literal":bands*literal, "band launch":bands*p.WB,
           "avoided nodes":nodes/p.U*S*setup*.62, "borrow":S*copy}
    # A graph can still need a record for every incoming strip. The
    # ceiling counts free suppression of every incident node.
    gross = pay.copy()
    gross.update({"literal":bands*(p.SEAL-bottom), "avoided nodes":nodes/p.U*S*setup,
                  "borrow":S*12*.045})
    assert all(v>=0 for v in pay.values())
    spans[mode] = dict(h=h,pay=pay,gross=gross,initial=a*int(r["initial_bytes"]),
                       direct=a*int(r.get("direct_bytes",r["initial_bytes"])))


def hint(mode, *, walk="slots", forward_only=True, reverse=False):
    g = spans[mode]
    h = g["h"]
    # One guarded random read in 16 KiB, one update, using the old
    # 2s pair area for ranks. Two unpredictable hit decisions in the
    # low-bit hint design. A bitmap consumes exactly the survivors.
    fixed = {"extra table":tariff, "raw F sum":S*4*issue + 256*N*2*issue,
             "key and mask":S*(11*issue+tick),
             "future test":S*3*issue if forward_only else 0,
             "lookup locality":S*.39,
             "stack and guards":S*5*issue,
             "advance gaps":S*2*issue, "hit decision":h*1.10*bad,
             "path update":h*(19*issue+.63+1.35+.70),
             "prepend bytes":g["initial"]*.10, "cold reserve":.063*S,
             "descending map":reverse*(S*2*issue+N*256*2*issue)}
    if walk=="slots":
        fixed["clear dead rank"]=h*(.31+3*issue)
        fixed["skip dead rank"]=S*2*issue+h*1.07*bad
    elif walk=="bits":
        fixed["bits"]=S*(1/8*.022+1.3*issue)+h*(6*issue+.41)
        fixed["decode bits"]=(S-h)*(6*issue+tick)+S/64*2.8
    elif walk=="chain":
        fixed["unlink"]=(S*9+h*21)*issue+h*.9
        fixed["next"]=(S-h)*p.L1
    elif walk=="sparse":
        fixed["live bitmap"]=h*(6*issue+.4)+S*(1/8*.022+1.3*issue)
        fixed["chunk choice"]=S/32*3.3+(S-h)*.52
    return fixed


def graph(mode, style):
    g, n = spans[mode], spans[mode]["h"]
    c = {"raw F":S*4*issue,"setup":N*256*.65,
         "key stores":S*21*issue,"hints":S*(.72 if mode=="B" else .95),
         "clear":tariff*(1 if mode=="B" else 2),
         "path flags":S*6*issue, "link":n*(11*issue+.90),
         "walk":n*(9*issue+1.32)+g["direct"]*.10,
         "write and read staging":S*16*.022, "long exception":S*.055,
         "hit checks":n*1.08*bad, "two roots":n*2.12*bad, "arena indexing":S*.37}
    if style=="bit":
        del c["two roots"]
        c["compact masks"] = S*12*issue + n*(.92+6*issue)
        c["two streams"] = (S-n)*2*(6*issue+tick)
    elif style=="mask":
        del c["hit checks"]
        c["two conditional scatters"] = S*(20*issue+.43)
    elif style=="paired":
        c["fixed final S"]=S*.62
        c["interval closure"]=(S-n)*.61
        c["arena indexing"]=S*.11
    elif style=="direct":
        c["clear"] = N*112_500*.022
        c["hints"] = S*1.88
        c["wide tag test"]=S*.29
    return c


def span(label,title,mode,cost,explain,extra=None):
    g=spans[mode]
    gross=g["gross"].copy()
    pay=g["pay"].copy()
    if extra:
        for k,v in extra.items():
            gross[k]=pay[k]=v
    p.put(label,title,gross,pay,cost,explain)


def offers():
    span("H1","Ascending L with one live future image hint","f-lo",hint("f-lo"),
         "One exact hit removes an A emission. Erase the earlier B slot and test on replay.")
    span("H2","Descending L with one live earlier image hint","T",hint("T",reverse=True),
         "Reverse the input scan and build reversed links, preserve the right contact order.")
    span("H3","Overwrite the hint even after a start has passed","A",hint("A",forward_only=False),
         "No future test. P7 counted 8,305 additional lost hits on training.")
    span("H4","Enumerate surviving image slots by trailing zeros","T",
         hint("T",walk="bits",reverse=True),
         "No skip branch per image slot. Pay per live bit even for solid words.")
    span("H5","Unlink erased image slots from a packed chain","T",
         hint("T",walk="chain",reverse=True),
         "Two neighbour patches move a dependent read back into the image traversal.")
    span("H6","Mark 32-slot image chunks with holes","f-lo",hint("f-lo",walk="sparse"),
         "Direct replay of full chunks, bit iteration otherwise. High hole frequency.")
    # Retain a general cold path for the multi-direction alternatives.
    for label,title,mode,style,reason in (
        ("H7","Match both directions in the same table","B","plain","Additional path records, direct cold chains."),
        ("H8","Separate image and domain hint tables","D","plain","More exact links, two hint tables."),
        ("H9","Use sentinel writes on misses in a two-way graph","D","mask","Avoid conditional link writes at the cost of scratch writes and selection."),
        ("H10","Mark roots and sinks using two live bitmaps","D","bit","Both endpoint scans pay even for full bitmaps."),
        ("H11","Pair the surviving orders by final B ordinal","B","paired","Place S by sink id in the same pass that resolves the path from each live A."),
        ("H12","Direct index one u16 per sixteen input rows","full","direct","Optimistic full recovery with validation tags. Pay the full 112.5 kB/block."),
    ):
        span(label,title,mode,graph(mode,style),reason)
    # Q pays the intact builder on fallback. Do not treat the table
    # copy as saved for blocks that return to stock.
    qcost=graph("Q","direct")
    qcost["missed borrow"]=S*copy*116/117
    span("H13","Direct register paths or the complete stock builder","Q",qcost,
         "116 of 117 training captures overflow the eight-letter stack word.")
    reverse=hint("r-lo",reverse=True)
    reverse["patch prior domain"] = spans["r-lo"]["h"]*(2*p.L1+14*issue)
    span("H14","Retire an already linked A position on an R hit","r-lo",reverse,
         "Keep the forward scan but rethread and repair the earlier domain gap.")
    # P6 branches in D and J. The conservative smaller signal.
    gm = 99694*a*bad
    im = 123408*a*bad
    gp = {"provisional G":S*(6*issue+.11), "unused write":(S-p.G)*.62,
          "dispatch":N*12*tick}
    ip = {"provisional I":S*(4*issue+.10), "unused write":(S-p.I)*.53,
          "dispatch":N*12*tick}
    def nodes(name,title,freed,charge,why,ceiling=None):
        p.put(name,title,{"copy":S*12*.045,"operation":ceiling or freed},
              {"copy":S*copy,"operation":freed},charge,why)
    nodes("Z1","Provisional G overwritten by S on zero width",gm,gp,
          "Re-store the pending G link until its successor becomes real.")
    nodes("Z2","Provisional I with the preceding S as default neighbour",im,ip,
          "Each following S gives the pending bottom successor for either width.")
    nodes("Z3","Both provisional slots in the original two loops",gm+im,
          {**gp,**ip,"combined live ranges":S*.17},
          "No new live nodes. Check generated branches and guard counts.")
    nodes("Z4","Group absent I by the repeated rank of adjacent S",im*.61,
          {"run end":S*.56,"extra loop":(S-p.I)*1.09,"dispatch":N*16*tick},
          "Replace per-pair decisions with one repeat-span test.",im)
    nodes("Z5","Append G and I by compacting eight possible starts",gm+im,
          {"flags":S*.43,"local offsets":S*.81,"bottom refs":S*.88,
           "spill and unfilled":p.N*16.0+S*.63},
          "Extra pass over tiny batches yields addresses but leaves predecessor stores.")
    nodes("Z6","Reserve a gap slot on both sides of each S",gm+im+.44*S,
          {"unused gap":(2*S-p.G-p.I)*.53,"cross links":S*1.27,"late close":S*.48,
           "displaced elimination":K*.12},
          "Fixed ids save count updates but expand the search footprint.")
    nodes("Z7","Advance the retained-byte map only on nonempty G",S*.29,
          {"catch up":p.G*.21,"trailing bytes":256*N*.63,"range proof":S*.11},
          "Multiple first bytes can share a rank through thick strips.",S*setup*.051)
    # P6 image share .366, scatter and write cursor an estimated .10
    # of the remaining constructor. Combined scratch accesses only once.
    img=S*setup*.466
    max_img=S*setup*.55
    nodes("J1","One L pass and a dense I range per byte",img,
          {"rank and id":S*.79,"pending patch":S*.65,"contiguous I":p.I*.69,
           "zero holes":(3*S+2*N-p.U)*.42,"seams":p.D*16+256*N*1.8,
           "guard pressure":S*.26,"displaced address":K*.06},
          "No image scatter or replay. Close the first unknown I for each byte.", max_img)
    nodes("J2","Pull I slots from the other end of the active arena",img,
          {"cursor":S*.51,"pending patch":S*.62,"I repair":p.I*1.59,
           "inert range":(3*S+2*N-p.U)*.35,"seams":p.D*18+256*N*1.9,
           "checks":S*.31,"displaced seal":p.T*.24},
          "The unused range is contiguous but each live terminal needs an extra backlink.",max_img)
    nodes("J3","Name I by previous S with a reserved first slot",img,
          {"ordinal selection":S*.61,"pending S":S*.56,"inert write":(S-p.I)*.63,
           "terminal neighbours":p.I*1.09,"seams":p.D*16+256*N*2,
           "checks":S*.38,"footprint":K*.11},
          "One slot per possible I removes the variable byte allocator.",max_img)
    nodes("J4","Use an exact byte-end table and stitch S chains backwards",img,
          {"predecessor":S*.53,"I append":p.I*1.16,"reserve edge":S*.51,
           "seam fix":p.D*19+256*N*1.21,"G repair":p.G*.49,
           "range guards":S*.35,"footprint":K*.08},
          "The last rank is known. Descending order still has a seam at the other end.", max_img)
    nodes("J5","Allocate I on a byte-sized stack of pending links",img,
          {"pending S":S*.86,"flush":S*.65,"pack":p.I*.76,"seam":p.D*21+256*N*2,
           "overflow and mixed loads":S*.47,"footprint":K*.10},
          "An eight-entry record cache fronts each byte. End fragments remain.")
    nodes("J6","Emit the stable rank scatter as zero or positive I deltas",im+S*.41,
          {"last rank by byte":S*.40,"seams":p.D*8+256*N*.62,
           "masked emit":S*.43,"flag decode":S*.24,"stack":S*.25},
          "One subtraction less on replay, with a per-byte predecessor on arrival.")
    nodes("J7","Order only first and last per byte, append fixed interior pairs",img,
          {"id by ordinal":S*.56,"mask width":S*.47,"patch S":S*.73,
           "I chain":p.I*.76,"first/last":p.D*19+256*N*2.4,
           "footprint":K*.12,"checks":S*.26},
          "Retain only byte seams as a second traversal, expand empty pairs.",max_img)
    # Compositions use only the non-erased fraction of the P6 opportunity.
    for ident,mode,rev in (("X1","T",True),("X2","f-lo",False)):
        costs=hint(mode,reverse=rev)
        alive=1-spans[mode]["h"]/S
        costs["masked surviving I"]=(ip["provisional I"]+ip["unused write"])*alive
        costs["interaction"]=S*.23
        span(ident,("Descending" if rev else "Ascending")+" hints with provisional I",
             mode,costs,"Still test dead slots. Credit only retained image gaps.",
             {"I misses":im*alive*.85})


def main(out):
    assert not p.items
    offers()
    assert len(p.items)==30
    # Reuse Round 1's schema and overlap function, leaving that list immutable.
    p.render(out)
    inputs = {"training":q,"normalization":{"S":a,"K":scale_terminal},
              "literal":literal,"copy":copy,"MISP":bad,"tick":tick,"header":tariff}
    (out/"training.json").write_text(json.dumps(inputs,indent=2)+"\n")


if __name__=="__main__":
    main(Path(sys.argv[1]))
