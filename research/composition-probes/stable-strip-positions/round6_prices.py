"""Round 6, prospective. Source the RLE1 hit stream from the builder's stable order."""
from pathlib import Path
import json,sys
import prices as p

def mean(tab,key,**fields):
    hits=[float(r[key]) for r in p.tsv(tab) if all(r[k]==str(v) for k,v in fields.items())]
    assert hits
    return sum(hits)/len(hits)

C=p.total("P38/exposure")
D=p.total("P31/joins")
V=p.total("P36/costs")
A=p.total("P30/counts")
S,Z,L,B,R,N,T=[C[k] for k in ("strips","boundaries","blocks","active","records","local_tests","local_third")]
M=A["bands"]
Q=V["queries"]
G=V["ranges"]
P=V["positions"]
H=V["hits"]
u=.25
miss=14
unit=p.S/S*p.tick
ratio=p.B/M*p.tick
w1=float(next(r["gain_ms"] for r in p.tsv("prices/rank") if r["key"]=="W1"))
q3=float(next(r["gain_ms"] for r in p.tsv("prices3/rank") if r["key"]=="Q3"))
p.base-=w1+q3
p.old_anchor={k:v-w1-q3 for k,v in p.old_anchor.items()}
scan=mean("P37/credit","scan")
joint=mean("P37/credit","combined")
credit=S*12*.022/p.tick
ceiling=S*12*.045/p.tick
all_saved={"both scan paths and lists":joint,"copy":credit}
best={"both scan paths and lists":joint,"copy":ceiling}
spill=.35*.25*(8786849+8107312)/2
branches={row["site"]:max(int(row["scalar"]),int(row["history"])) for row in p.tsv("P38/branches")}
def bc(*names):
    return sum(branches[k] for k in names)*miss
def memory(mode):
    # Model front retained in the backing level with probability .60.
    return .6*mean("P39/means","extra",mode=mode,warm=1)+.4*mean("P39/means","extra",mode=mode,warm=0)
def solve(col="total",kind="select",size=1024):
    return mean("P37/charges",col,method=kind,limit=size,cost=.8)
def add(key,title,cap,removed,debit,note):
    def scale(x):
        return {k:v*unit for k,v in x.items()} if isinstance(x,dict) else x*unit
    p.put(key,title,scale(cap),scale(removed),scale(debit),note)
def body(key,title,costs,note):
    add(key,title,best,all_saved,costs,note)

def sweep(name):
    n,t=C[name+"_tests"],C[name+"_third"]
    return (n*28*u+t*22*u+D["pair"]*33*u+D["triple"]*36*u+
            bc(*(name+"_"+k for k in ("loop","overlap","later","kloop","covers","triple")))+
            .6*bc(name+"_advance"))

common={
    "boundary captures":Z*20*u+bc("right_match","right_clip","range_present")+L*148,
    "bound and clip":B*83*u+bc("prev","next"),
    "local joins":sweep("local"),
    "suffix filter":(R+D["pair"])*10*u+bc("j2","j3"),
    "interval control":bc("within")+L*76+B*18*u,
    "joint solve":solve(),
    "overlap risk":G*14*7*u+P*1.2,
    "guard and mode":L*175+(124220+50976+30691)*2*u,
    "BM8 risk":spill,
    "residual seal and edit movement":M*1.4*u+Q*9*u,
}
# Incremental instructions: producer L, existing image F, decode a D item,
# additional pressure across L/F, serial issue per strip. Include stores and
# address and slice checks, using the original full replay as the baseline.
shapes={
 "temporary":("ordinal",2,7,25,2,.18),
 "indexed":("ordinal",4,8,25,2,.18),
 "quad":("direct4",4,4,14,2,.095),
 "three":("triple",3,6,21,2,.18),
 "column":("column",1,8,24,3,.21),
 "bits":("packed",1,14,26,4,.23),
 "high":("high",13,1,26,4,.25),
 "highcol":("highcol",14,1,28,4,.25),
 "wide":("high4",12,4,15,3,.29),
 "second":("after",0,0,21,1,.12),
 "sparse":("sparse",8,1,27,3,.17),
}

def design(style):
    mode,l,f,d,reg,dep=shapes[style]
    costs={**common,"L scatter":l*S*u,"F install":f*S*u,"D access":d*R*u,
           "producer memory":memory(mode),"register pressure":reg*S*u,
           "dependence":dep*S}
    if style in ("high","highcol","wide","sparse"):
        costs["cursor initialization"]=Z*8*u
    if style=="second":
        costs["re-read F in L order"]=S*27*u+Z*8*u
    if style in ("temporary","indexed","high","highcol"):
        costs["raw index and guard"]=Q*(10*u+1.9)
    if style=="bits":
        costs["full-size guard"]=L*64+Q*19*u
    return costs


def builders():
    opts=[
        ("F01","temporary","Borrow each S bottom until its F visit, then store Y and raw ordinal",
         "New load shares the bottom line, consume the ordinal before overwriting the pending bottom link"),
        ("F02","indexed","Pair domain id with high ordinal at L, install Y from node widths",
         "Narrow only, retain the low-id domain assertion"),
        ("F03","quad","Scatter rank, id, X and width and replace id with Y at F",
         "No gather of raw triples in the join, full fourth word in hot scatter"),
        ("F04","three","Scatter rank, id and X and recover width by adjacent differences",
         "Need a right sentinel and a next record at each terminal query"),
        ("F05","column","Borrow bottom for X, write X into a parallel column at F",
         "Two outputs during the sensitive F replay"),
        ("F06","bits","Pack X, Y and rank into 60 bits after the node read",
         "Bounds first, no reliance on truncation for malformed rows"),
        ("F07","high","Produce Y inside a packed per-byte cursor at L",
         "High-half width addition, rank and id plus ordinal and Y"),
        ("F08","highcol","Produce Y at L in a separate dense search column",
         "Additional random stream even where no terminal query lands"),
        ("F09","wide","Scatter X and Y at L and recover width from node at F",
         "Width access and widened cursor both remain"),
        ("F10","second","Preserve both original sweeps and build a fresh F map in spare header",
         "Another L-order traversal pays for an independent coordinate stream"),
    ]
    for key,style,title,note in opts:
        body(key,title,design(style),note)


def gather():
    d=design("temporary")
    r=d.copy()
    r["local joins"]=sweep("global")
    r["sorted scratch"]=R*(9*u+1.4)
    body("G61","Join D globally after emitting all clipped intervals into scratch",r,
         "Avoid local exits, but the third cursor crosses unrelated bytes")
    r=d.copy()
    r["boundary captures"]=S*6*u+bc("all")+R*13*u
    body("G62","Detect each diagonal with an unsigned L interval test",r,
         "Keep explicit slice starts and ends for both hull neighbours")
    r=d.copy()
    r["boundary captures"]=(C["ends_select"]+C["start_select"])*(10*u+1.3)+bc(
        "has_strip","ends_select_loop","start_select_loop")+C["ends"]*14*u+Z*5*u
    body("G63","Binary search each occupied F slice twice for its active strip window",r,
         "Read both X and width, including all unsuccessful occupied slices")
    r=d.copy()
    r["boundary captures"]=S*4*u+bc("window")+(R+C["extra_window"])*18*u+Z*7*u
    body("G64","Conservative L bucket window with exact cold clipping",r,
         "291 extra candidates in P38")
    r=d.copy()
    r["local joins"]=(1-D["envelope_out"]/R)*sweep("local")
    r["coarse byte sieve"]=R*18*u+B*38*u+miss*B*.75+D["middle"]*73
    r["remaining hull guards"]=D["envelope_out"]*3
    body("G65","Reject entire bytes by an outer D envelope before local joins",r,
         "Only 3567 records out, suffix test still required even on a negative")
    r=d.copy()
    r["local joins"]=D["pair"]*110*u+R*4.8*(10*u+.73)+R*9+T*17*u
    body("G66","Binary search next translated strip independently for each D",r,
         "Monotone pointers use fewer comparisons at these lengths")
    r=d.copy()
    r["interval control"]+=R*18*u+bc("within")+.34*bc("local_advance")
    r["local joins"]*=.93
    body("G67","Emit D and join it immediately with pending opposite intervals",r,
         "Touches each boundary once but a long interval can hold several shorter ones")
    for name,label,title in (("all","G68","Project all D and pair gaps before checking J1"),
                             ("outer","G69","Use a hull from only thin mass and first and last D"),
                             ("raw","G70","Compute the exact raw J2 hull from queue positions")):
        def count(field,mode):
            return sum(int(v[field]) for v in p.tsv("P35/summary") if
                       v["bound"]==mode and int(v["length"])<4)
        r=d.copy()
        extra=count("subranges",name)-count("subranges","adjacent")
        rows=count("positions",name)-count("positions","adjacent")
        slices=count("portions",name)-count("portions","adjacent")
        r["joint solve"]+=extra*(solve("probe")+solve("projection"))/Q+rows*7.5+slices*110
        if name=="all":
            r.pop("suffix filter")
        if name=="raw":
            r["queue lookups"]=p.total("P35/blocks")["lower_cmp"]*(13*u+6.1)+B*44*u
        if name!="raw":
            r["bound and clip"]*=.42
        body(label,title,r,"Guard exposure and unsuccessful subranges still count, even with fewer endpoints")


def project():
    d=design("temporary")
    r=d.copy()
    r["joint solve"]=solve(kind="branch")
    body("J61","Branch at every Y comparison before projecting to Band",r,
         "Reduced probes, increased direction risk")
    r=d.copy()
    r["joint solve"]-=solve("probe")*.82
    r["coarse index"]=102960*(6*u+.4)+S*3*u+L*900
    body("J62","Supply one Y hint per 1024 raw rows for terminal projection",r,
         "Needs every gap and an end guard even when no hit")
    r=d.copy()
    r["joint solve"]+=P*12*3.3-solve("lookup")+P*13
    body("J63","Resolve each position by an independent Band search",r,
         "Lose adjacent-end reuse on wide intervals")
    r=d.copy()
    r["joint solve"]-=solve("lookup")*.9
    r["merge terminal order"]=M*5*u+G*12*13*u+G*miss*5+P*.6
    body("J64","Sort the sparse intervals and intersect in the seal traversal",r,
         "Adds a current-coordinate test to each band")
    r=d.copy()
    r["joint solve"]-=solve("staging")*.8
    r["dense staging"]=P*(18*u+2.2)+L*1024*.09
    r["discard duplicates"]=P*12*u+H*6*u
    body("J65","Use one temporary pre-edit record for every raw occurrence",r,
         "No range carry, more temporary records before hit validation")
    r=d.copy()
    r["joint solve"]+=.78*solve("probe")
    r["sort to advance"]=G*19*u+V["split"]*22*u+Q*(23*u+.2*miss)
    body("J66","Advance all live raw ranges in breadth rounds by current strip",r,
         "Few simultaneous ranges for long chains, sort and active state stay live")
    r=d.copy()
    r["joint solve"]=solve(size=64)
    a=p.tsv("P36/limits")[0]
    accepted=(int(a["inline"])/A["scan_inline"]+int(a["bytes"])/A["scan_long_bytes"])/2
    add("J67","Only spend 64 Y probes before general recovery",best,
        {"covered joint":joint*accepted,"copy":credit},r,
        "Nine recoveries re-execute the seal tests after the sparse setup")
    r=d.copy()
    r["joint solve"]*=.89
    r["different way"]=(A["searches"]-3902)*(56+21)+S*6*u+G*24*u
    body("J68","For interiors walk from first F toward G instead of the terminal gap",r,
         "11063 forward searches, extra raw G prefix needed as well")
    r=d.copy()
    r.pop("suffix filter")
    r["joint solve"]*=.78
    r["bound and clip"]*=.55
    r["retained suffix controls"]=M*.21
    add("J69","Leave suffix flags alone and locate only interior hits",best,
        {"interior":scan+mean("P37/events","U",part="edit_interior"),"copy":credit},
        r,"Same Y index and joins for only the interior portion")
    r=d.copy()
    r["joint solve"]-=solve("probe")*.68
    r["sampled rank"]=S*2.7*u+S/16*18*u+Q*16*(3*u+.7)
    body("J70","Sample exact Y every sixteen strips and linearly bracket",r,
         "Two indices to maintain for a small number of actual lookups")


def negative():
    for mode,label in (("middle","N61"),("triple","N62"),("full","N63")):
        r=design("sparse")
        for k in ("joint solve","overlap risk","suffix filter"):
            r.pop(k)
        r["boundary cursor masses"]=B*9*u+Z*5*u
        if mode=="middle":
            r["local joins"]-=T*22*u
            r["stamp pair"]=D["pair"]*20*u+R*4*u
        if mode=="full":
            r["fourth test"]=R*3*u+S*5*u+Q*4+67*75
        add(label,{"middle":"Keep only middle strip membership in a D pair",
                   "triple":"Prove no three translated D before considering interiors",
                   "full":"Disprove all fourth memberships before inspecting interiors"}[mode],
            {"interior":scan,"copy":ceiling},
            {"negative":mean("P32/allowances","gross",mode=mode),"copy":credit},r,
            "Only negative blocks can skip the original interior predicates")
    r={"L active test":S*3*u+bc("all"),"seal mode":M*.19,
       "BM8 risk":spill,"state":Z*3*u,"borrow":.4*283108}
    add("N64","Set a block-wide possible flag on the first diagonal only",
        {"scan":scan,"copy":ceiling},{"absent":A["no_diagonal"]*scan/L,"copy":credit},r,
        "Every training block has a diagonal strip")


def main(out):
    builders()
    gather()
    project()
    negative()
    assert len(p.items)==34
    p.render(out)
    f=out/"ledger.json"
    d=json.loads(f.read_text())
    d["round6"]=dict(reference=p.base,w1=w1,q3=q3,unit=unit,unit_bands=ratio,copy=credit,
                   ceiling=ceiling,scan=scan,joint=joint,common=common,shapes=shapes,misses=branches)
    f.write_text(json.dumps(d,indent=2)+"\n")
    f=out/"prices.md"
    f.write_text(f.read_text().replace("# Prices on the direct route",
                 "# Round 6 · raw positions over Q3").replace("125.757 ms",f"{p.base:.3f} ms (projected Q3)"))


if __name__=="__main__":
    main(Path(sys.argv[1]))
