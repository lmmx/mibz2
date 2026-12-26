"""F9. Joint prices, including support and rejection, from training traces only."""
from collections import Counter
import csv
from dataclasses import dataclass
import io
import json

from admission import SHORT, total
from lab import HOME, digest
from paper import joint, ranking
from prices import Ledger, R, SHAPES, X1
from views import PRED

DATA = R/"f8"
SAVE = R/"f9"
SOURCES = {
    "O":"original u32 interval",
    "T":"u16 start",
    "P":"u16 two-byte start",
    "Q":"u16 four-byte start",
    "F":"fixed head by suffix index",
    "A":"direct 8-byte, 14-bit",
    "B":"direct 8-byte, 15-bit",
    "C":"direct 16-byte, 14-bit",
    "D":"direct 4-byte, 15-bit",
    "E":"direct 32-byte, 14-bit",
    "H":"direct fixed stride",
    "M":"medium exact widths, 32 ordinals",
    "N":"medium exact widths, 64 ordinals",
}
CRC = {"V":"four vector masks", "X":"one shuffle table",
       "S":"scalar swaps", "Z":"ordinary CRC"}
DIRECT = {"A":(8,14),"B":(8,15),"C":(16,14),"D":(4,15),"E":(32,14)}
CELL = {"T":1, "P":2, "Q":4}


@dataclass(frozen=True)
class Plan:
    form: str
    head: int = 128
    k: int = 8
    crc: str = "X"
    scale: int = 8

    @property
    def guard(self):
        f = self.form
        if f in ("O","F"):
            return "strict"+str(self.scale)
        if f in CELL:
            return "start16" if f=="T" else "offset"+str(CELL[f])
        if f in DIRECT:
            s, b = DIRECT[f]
            return f"d{b}s{s}"
        if f == "H":
            return "fixed"+str(self.head)
        assert f in ("M","N")
        return f"w{self.head}b"+("5" if f=="M" else "6")

    @property
    def name(self):
        return f"{SOURCES[self.form]}, {self.head} B, {self.k} codes, {self.scale} B, {CRC[self.crc]}"

    @property
    def key(self):
        return f"{self.form}{self.head}k{self.k}s{self.scale}{self.crc}"


def plans():
    for f in SOURCES:
        for head in (64,128):
            yield Plan(f, head)
    for f in ("O","F","B"):
        for k in (2,4,16):
            yield Plan(f,128,k)
        for method in ("V","S","Z"):
            yield Plan(f,128,8,method)
    for f in ("O","F"):
        yield Plan(f,scale=4)


def rows():
    f = HOME/"admission-train.tsv"
    assert digest(f)==json.loads((DATA/"admission-train.json").read_text())["digest"]
    with f.open() as stream:
        return [{k:int(v) for k,v in d.items()} for d in csv.DictReader(stream,delimiter="\t")]


def section(q, prefix):
    return Counter({k[len(prefix):]:v for k,v in q.items() if k.startswith(prefix)})


def crc_price(b,d,x):
    """Retain F3 credits and debits except replacing explicit costs below."""
    prefix = f"h{d.head}_"
    entire = section(x,prefix)
    data = {"all":x,"cut":{str(h+1):section(x,f"h{h}_") for h in (64,128)}}
    cap = {"actions":{f"{d.head+1}..16384":dict(
        entries=entire["codes"],entry_bytes=entire["code_bytes"],entry_tail=entire["tail"])}}
    temp = Ledger(b.output,b.layout)
    joint(temp,"shape",d.head+1,"four","","",data=data,cap=cap)
    rec = temp.entries["shape"]
    factor = b.output*1e6/X1
    free,save,cost = [{k:v*factor for k,v in rec[m].items()} for m in ("ceiling","removed","added")]
    del cost["short bound premium"]
    if d.crc=="Z":
        del free["CRC and seams"]
        del save["retired full steps"]
        cost = {k:v for k,v in cost.items() if k in
                ("wider moves","dictionary inspect","descriptor schedule","tape pad",
                 "page preflight","exact final escapes")}
        return free,save,cost,0,0
    # Control vector group has 27 instructions. The F3 jump premium
    # already includes 9 marker and 12 action instructions. Above 48
    # pay the excess even though some of it can overlap the CLMULs.
    p = b.rates
    u = p["issue"]
    steps = entire["tile_full64"]
    marks = entire["visits"]
    regular, jump = {"X":(27,65),"V":(27,69),"S":(50,101)}[d.crc]
    cost["regular lowering"] = (regular-27)*steps*u
    cost["jump lowering"] = (jump-48)*marks*u
    if d.crc=="X":
        cost["shuffle footprint"] = 4096*10*p["zero"] + marks*(u+0.15*p["l1"])
    # Include an initial step per tile and its at-most-64-byte load.
    # The multiply ceiling also includes the dictionary and two
    # scalar preconditioners (per tile and per selected entry).
    reads = 64*(steps+marks+x["tiles"])
    mul = 8*(steps+marks+x["tiles"]+(entire["code_bytes"]-entire["tail"])//64)
    mul += entire["codes"]+x["tiles"]
    return free,save,cost,x["output"]-reads,8*x["crc_steps"]-mul


def dispatch(d,shape,allrows,x,work,book):
    """Same cost on every training block for the binding and fallback."""
    free,save,cost = book
    u,c,h,z,copy = [shape[k] for k in ("issue","clk","hot","zero","copy")]
    k=d.k
    visits = work["exits"]
    groups = work["groups"]
    # Full groups: eight instructions per short plus four shared
    # instructions (including pointer increments), up to J padding.
    # Do not claim any loop edge saving on a partial group.
    free["shared group tests"] = save["shared group tests"] = (3*k-4)*groups*u
    cost["early exits"] = (visits*3+x["pages"]*5)*u
    cost["new branch mix"] = PRED[k]*visits*shape["miss"]
    cost["clamp and rebase"] = work["views"]*6*u
    cost["short suffix"] = work["exact_short"]*13*u
    cost["late exits"] = (work["exact_long"]*4+work["exact_pages"]*12)*u
    # Ordinary sealed dictionary for refusal. The spare and packed
    # vectors stay initialized across jobs. Grant reuse after 20
    # concurrent cold dictionaries, always clear tags for every block.
    n = allrows["blocks"]
    sealed = allrows["dict_codes"]-allrows["edit_words"]
    slots = SHORT
    ordinal = allrows["bytes"+str(d.scale)]
    cost["preflight and raw routing"] = n*40*u
    cost["ordinal and inverse"] = sealed*(shape["cursor"]+5*u+2*z)
    cost["raw lookup for RLE"] = 2*allrows["edit_words"]*shape["l1"]
    cost["binding"] = allrows["bands"]*6*u
    cost["spare and packed"] = (17*sealed+ordinal)*copy
    cost["cold and tag clear"] = (20*(slots*(16+d.scale)+16)+n*slots)*z
    cost["edit return"] = allrows["edit_words"]*(21*u+shape["l1"]+16*copy)
    cost["queue and additional hot bytes"] = (ordinal+17*sealed)*h
    cost["conflicting lines"] = 0.1*c*x["crowded"+str(d.scale)]
    cost["split reads"] = 0.5*c*x["split4x"+str(d.scale)]/4
    # Leave the original grant for shortening the LONG bounds test.
    # Charge controls for inlined continuation and marker formation
    # as well as the F3 marker read/write, no external call permitted.
    cost["continuation limits"] = work["selected"]*5*u
    cost["failed entry"] = (allrows["blocks"]-x["blocks"])*35*u


def sources(d,p,x,work,book):
    """Charge real starts, guards, hot copies and cold capacities."""
    f,head=d.form,d.head
    u,c,h,z,copy = [p[k] for k in ("issue","clk","hot","zero","copy")]
    free,save,cost = book
    visits = work["exits"]
    small = visits-work["selected"]
    n = x["blocks"]
    # At most one first dependent source address removed. Apply only
    # one quarter of the L1 prior. No grant against observed misses.
    if f in (*DIRECT,"F","H"):
        free["source dependency"] = visits*p["l1"]
        save["source dependency"] = 0.25*visits*p["l1"]
    if f=="O":
        cost["interval guard"] = 4*u*visits
        return 0
    if f in CELL:
        scale = CELL[f]
        extent = 65536*scale+head
        extra = x["zero16"] if scale==1 else n*65536*scale-x["tape"]
        cost["extent packing"] = (4*u+4*copy)*x["dict_long"]
        if scale>1:
            cost["align entries"] = x["tape"]*(copy+h)+x["dict_long"]*(5*u+scale*z)
        cost["tape guard"] = z*max(0,extra)+n*head*z
        cost["load starts"] = (1 if scale==1 else 2)*u*visits
        return extent
    if f=="F":
        # Compact suffix index, even a dead short append takes one head.
        size = head*x["suffix"]
        cost["make head slab"] = size*(copy+h)+x["suffix"]*(6*u+4*copy)
        cost["head population"] = 20*head*1024*z
        cost["head index"] = 3*u*visits
        cost["late descriptor"] = 3*u*work["selected"]
        return head*1024
    if f in (*DIRECT,"H"):
        fixed = f=="H"
        scale, bits = (8,15) if fixed else DIRECT[f]
        extent = ((1<<bits)-SHORT)*scale+head+64
        size = (x["fixed_peak"+str(head)]-n*SHORT)*8 if fixed else x["direct_data"+str(scale)]
        extra = size//scale-x["suffix"]
        # Cells are producer IDs as well. Even holes have live lens
        # tags until the editor is done, and addresses in ordinary
        # slots must remain readable if the stock route is taken.
        cost["sparse edit layout"] = extra*z+20*((1<<bits)-SHORT)*16*z
        cost["pack direct"] = size*(copy+h)+x["dict_long"]*(11*u+2*copy)
        cost["direct view"] = 20*extent*z
        cost["address guard"] = (1+int(scale>8))*u*visits
        if fixed:
            cost["pointer for extension"] = (3*u+p["l1"])*work["selected"]
        return extent+((1<<bits)-SHORT)*17
    if f in ("M","N"):
        bits = 5 if f=="M" else 6
        slots = (head-16)*(1<<bits)
        # The ID class determines the length and the large exit.
        # Remove only the n=end-start dependency on medium lengths.
        free["medium length"] = p["l1"]*small
        save["medium length"] = u*small
        cost["zip lengths"] = (p["cursor"]+4*u)*x["dict_long"]
        cost["class holes"] = (20*16+n)*slots*z
        cost["ordinary address"] = 3*u*visits
        return slots*17
    raise ValueError(f)


def price(b,design,items):
    q=total(items)
    x=total(items,design.guard)
    w=section(x,f"h{design.head}k{design.k}_")
    assert q["blocks"]==117 and x["fit_raw"]==x["blocks"]
    free,save,cost,rd,mul=crc_price(b,design,x)
    book=(free,save,cost)
    dispatch(design,b.rates,q,x,w,book)
    cost["branch alignment"] = (0 if b.layout=="D" else 2)*w["groups"]*b.rates["issue"]
    mem=sources(design,b.rates,x,w,book)
    b.price(design.key,design.name,free,save,cost,design.guard,SOURCES[design.form])
    e=b.entries[design.key]
    e.update(blocks=x["blocks"],eligible_bytes=x["output"],groups=w["groups"],
             read_fraction_saved=rd/q["output"],multiply_fraction_saved=mul/(8*q["crc_steps"]),
             nominal_extra_bytes=mem+SHORT*(17+design.scale)+16,
             short_ops=8*design.k+(4 if b.layout=="D" else 6),
             jump_ops={"V":69,"X":65,"S":101,"Z":0}[design.crc])
    return e


def main():
    items=rows()
    output=total(items)["output"]
    entries={}
    index={p.key:p for p in plans()}
    for layout in SHAPES:
        b=Ledger(output,layout)
        for plan in index.values():
            price(b,plan,items)
        entries[layout]=b.entries
    records=ranking(entries)
    for r in records:
        e=entries["D"][r["tag"]]
        for key in ("blocks","eligible_bytes","groups","read_fraction_saved",
                    "multiply_fraction_saved","nominal_extra_bytes"):
            r[key]=e[key]
        r["eligible"] &= (e["read_fraction_saved"]>=0.20 and e["multiply_fraction_saved"]>=0.20)
    stream=io.StringIO()
    writer=csv.DictWriter(stream,fieldnames=list(records[0]),delimiter="\t",lineterminator="\n")
    writer.writeheader()
    for r in records:
        writer.writerow({k:f"{v:.8f}" if isinstance(v,float) else v for k,v in r.items()})
        print(f'{r["tag"]:11} {r["blocks"]:3} {r["free_D"]:6.2f} '
              f'{r["save_D"]:7.3f} {r["save_J"]:7.3f} {r["stress_J"]:7.3f} {r["eligible"]}')
    SAVE.mkdir(parents=True,exist_ok=True)
    (SAVE/"rank.tsv").write_text(stream.getvalue())
    # Components for all choices. No temporary result is needed for audit.
    (SAVE/"prices.json").write_text(json.dumps(entries,sort_keys=True,indent=1)+"\n")


if __name__=="__main__":
    main()
