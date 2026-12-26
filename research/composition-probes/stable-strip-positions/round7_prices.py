"""Prospective round seven. Each term is in P0 training U before scaling."""
from pathlib import Path
import json,sys
import prices as p


def rows(table,**criteria):
    hits=[r for r in p.tsv(table) if all(r[k]==str(v) for k,v in criteria.items())]
    assert hits
    return hits


def mean(table,field,**criteria):
    a=[float(r[field]) for r in rows(table,**criteria)]
    return sum(a)/len(a)


def values(table,**criteria):
    r,=rows(table,**criteria)
    return {k:int(v) for k,v in r.items() if v.isdecimal()}


prior={k:mean(file+"/rank","gain_ms",key=k) for file,k in
       [("prices","W1"),("prices3","Q3"),("prices6","F03")]}
p.base-=sum(prior.values())
p.old_anchor={k:v-sum(prior.values()) for k,v in p.old_anchor.items()}
S=375526
B=398488
L=117
G=265107
I=245713
Z=256*L
u=.25
miss=14
unit=p.S/S*p.tick
# F03 already incurs the P41 BM8 pressure. No credit for the reverse.
# Use the same per-instruction and branch prices as P44–52.
i_slot=27*u
g_slot=29*u
literal=sum(mean("P48/pcs","rate",region=v) for v in ("shared","append"))-.5*(4.880+4.878)
bottom=sum(mean("P48/pcs","rate",region=v) for v in ("bottom","advance"))
R=p.total("P38/exposure")["records"]
Q=p.total("P36/costs")["queries"]
P=p.total("P36/costs")["positions"]
# Budget for guard materialization and cold fallback. All samples fit
# P51's check. Still test the bound before using any of the grant.
fixed={"entry and fallback test":L*117,"recovery outline and guard":L*145,
       "other stage pressure":B*.60*u}


def price(key,title,credit,debit,note,extra=0):
    def scale(v):
        return {k:x*unit for k,x in v.items()}
    p.put(key,title,scale(dict(credit,upper=extra)),scale(credit),scale(debit),note)


def cache(mode,eager=0):
    return sum(weight*max(0,mean("P50/summary","extra",mode=mode,warm=w,eager=eager))
               for w,weight in [(0,.40),(1,.60)])


def expect(k):
    return values("P52/summary",rule=k)


def exactcredit(k):
    return {part:mean("P52/gross",part,rule=k) for part in ("elim","issue","bottom_advance","seal")}


def exact():
    # P50 modes and separate issue assumptions. s-sized costs affect every
    # strip. The guide is additional only on positive entries.
    source={
        #          extra G   extra I   all S   D    inverse  table     serial
        "tail":   (7.0,       0,        0,    0,     0,   "guarded", .16),
        "full":   (7.0,       0,        0,    0,     0,   "tail",    .16),
        "word":   (5.5,       5,        0,    0,     0,   "word",    .52),
        "excess": (6.5,       5,        0,    0,     0,   "excess",  .49),
        "packed": (7.0,       0,        4.5,  9,    10,   "compact", .18),
        "raw":    (7.0,       0,        4,    6,    11,   "ordinal", .22),
    }
    # New I includes original positive check only once. Per ordinary I
    # amortize a positive lookup and e.g. compare, boolean flags and step.
    # Reuse the B range to skip one ordinary pending bottom update.
    for key,title,method,k,schedule,why in [
      ("C71","Advance by end and close a run from the next known miss","tail","end","nested",
       "New contiguous I prefix, update one pair of B neighbours per run"),
      ("C72","Emit or replace the current common I on each matching step","tail","end","eager",
       "Use selects for first G and last I, no flush on a failed lookup"),
      ("C73","Keep a pending pair and test for it at every failed lookup","tail","end","delayed",
       "Smaller live loop, new closure branch at each ordinary I"),
      ("C74","Use a single packed end then width comparison for the run","tail","end_width","nested",
       "Loss on equal ends with different widths priced from P52"),
      ("C75","Advance by the other endpoint and infer width from the two starts","tail","start","nested",
       "Same proof with distinct ordered visibility"),
      ("C76","Order by start and width with no separate end calculation","tail","start_width","nested",
       "Holes near equal ends can advance past the correct pair"),
      ("C77","Restart the outer loop with a replay of its first miss","tail","end","replay",
       "A repeat must be side-effect free up to the transition"),
      ("C78","Keep the first matched G and append that id directly on A","tail","end","reuse",
       "Avoid a fresh C by accepting noncontiguous A and rewriting both A endpoints"),
      ("C79","Limit the new guide to complete spare space after 3s+3 cells","full","end","nested",
       "Avoid splitting the original grant, refuse block 79 under fresh length"),
      ("V71","Spend only one free header word per G and infer L ordinal from id","word","end","nested",
       "Fetch X from raw L with a dependent id minus q subtraction"),
      ("V72","Use high 12 bits of X for the ordinal difference and read width from G","excess","end","nested",
       "Recover the original formation when any difference exceeds 4095"),
      ("V73","Pack id and width into a three-word scatter and infer width after installation","packed","end","nested",
       "Use adjacent Y minus rank for sparse width recovery, guard original widths"),
      ("V74","Pack id and L ordinal, read X and width from the borrowed raw strip","raw","end","nested",
       "The diagonal and inverse tests must recover the original coordinate"),
      ("V75","Split the first successor of the hit into a separate entry","tail","end","fast_next",
       "Fall back to positive-first testing after a single absent I"),
      ("V76","Test a chained match before testing for an absent I","tail","end","nested_hit",
       "Look up even on a zero gap inside a run"),
      ("V77","Branch to an update of the current C on each extension","tail","end","eager_branch",
       "A first hit installs C, later ones increment its width and move the end only"),
    ]:
        a=expect(k)
        c=exactcredit(k)
        h,j,t=a["hits"],a["joins"],a["groups"]
        lg,li,ls,ld,lq,mode,serial=source[method]
        br={"eager":"choice","reuse":"nested"}.get(schedule,schedule)
        # Three-ordering compare AND full-width equality, or a
        # raw-packed cmp at a modest discount (including step).
        lookup={"end":14,"end_width":11,"start":14.5,"start_width":11.5}[k]
        eager=schedule in ("eager","eager_branch")
        probe=I+(a["inner_entries"]-h if schedule=="nested_hit" else 0)
        d=dict(fixed)
        d.update({"G guide":G*lg*u,"entry and query":probe*(li+lookup)*u,
                  "scatter and read":(ls*S+ld*R+lq*Q)*u,
                  "serial data":probe*serial,"decision":miss*(.7*a[br]+.3*a[br+"_h"]),
                  "G detach":h*11*u,"control tail":h*3*u+t*5*u,
                  "link closure":t*21*u,"guide data":cache(mode,int(eager)),
                  "state and bounds":2.75*S*u})
        if schedule=="eager":
            # Renewal has no slot credit over an existing prefix write.
            d["link closure"]=h*22*u+j*17*u
            d["selects"]=h*5*u
            d["state and bounds"]=3.25*S*u
        if schedule=="eager_branch":
            d["link closure"]+=j*18*u
        if schedule=="delayed":
            d["pending"]=I*1.7*u
            d["state and bounds"]=2.5*S*u
        if schedule=="replay":
            d["repeat"]=mean("P52/gross","repeated_entry",rule=k)+t*lookup*u
        if schedule=="fast_next":
            d["extra header"]=h*3*u
        if schedule=="reuse":
            c["fewer fresh I"]=t*i_slot
            d["link closure"]=(t-a["singleton"])*18*u
            d["irregular A"]=(I-j)*6*u+t*9*u
            d["additional memory"]=t*.95
        if method=="full":
            rate=78261/79437
            c={name:val*rate for name,val in c.items()}
            # Charge every lookup on the basis that recycled storage
            # could admit the missing block.
        if method in ("excess","packed","word"):
            d["guard for encoding"]=G*1.2*u
        price(key,title,c,d,why)


def other_keys():
    for k,rule,title in [
        ("K71","scaled","Apply a distance-scaled jump after a missed end test"),
        ("K72","fold2048","Find an exact gap in one of 2048 folded end positions"),
        ("K73","fold4096","Double the folded directory to reduce evictions"),
        ("K74","next2048","Use the next linked G instead of probing the short table during a run"),
        ("K75","next4096","Reserve the next linked G on a match in the long folded table"),
        ("K76","tile16","Allocate a full directory indexed by end divided by 16"),
    ]:
        a=values("P49/summary",rule=rule,inner=1)
        j,h,t=a["joins"],a["hits"],a["groups"]
        el=mean("P49/gross","elim",rule=rule,inner=1)
        c={"elim":el,"I and bottom":j*(i_slot+bottom),"seal":a["saved_bands"]*literal}
        table=rule!="scaled"
        prefer=rule.startswith("next")
        entries=0 if not table else (16 if rule=="tile16" else int(rule[-4:]))
        d={**fixed,"G write":G*(8 if table else 7)*u,"end test":I*(16 if table else 19)*u,
            "match":miss*(.7*a["miss"]+.3*a["hist"]+a["ordinal"]),
            "A and B":(11*h+21*t)*u,"live ranges":3*S*u,
            "placement":(h*3+t*5)*u,"loop transitions":.08*miss*a["groups"]}
        if table:
            d["clear"]=(94606214/16 if entries==16 else L*entries)*.25*u
            # Non-monotone matching compares q+1 even with two successes.
            d["jump or follow"]=h*(7 if prefer else 4)*u+t*5*u
            if entries==16:
                d["allocation and cold fills"]=94606214/16*(5/8+.11)
                d["table probes"]=I*1.0
            else:
                d["guide data"]=cache(rule)
            d["indirection"]=I*.46
        else:
            d["guide data"]=cache("guarded")
            d["serial"]=I*.22
        price(k,title,c,d,"Price lost witnesses. A new allocation is charged only to K76"
              if table else "Branch-free jump magnitude, extra arithmetic on a miss")


def adjacent():
    # The positive occupied stretch gives both neighbours but leaves
    # residual placements. Credit physical slots only once.
    for key,rule,defer,title in [
        ("A71","end_unit",False,"Match occupied runs by end and trim both neighbouring gaps"),
        ("A72","start_unit",False,"Locate occupied runs by start with a pending previous I"),
        ("A73","end_scaled",False,"Make a distance-scaled jump between occupied witnesses"),
        ("A74","end_fold2048",False,"Fold the end of an occupied stretch and test its physical successor"),
        ("A75","end_fold4096",False,"Trade a larger folded occupied table for fewer residuals"),
        ("A76","end_catch",False,"Catch up through every missed occupied stretch before testing"),
        ("A77","single",False,"Accept a matched stretch only when both outside decisions agree"),
        ("A78","end_unit",True,"Delay each positive G until the last possible adjacent trim"),
        ("A79","start_unit",True,"Delay G while advancing by the start of each occupied stretch"),
    ]:
        a=values("P47/events",rule=rule)
        h,t,j=a["hits"],a["added_C"],a["claims"]
        c={"elim":mean("P48/credit","elim",rule=rule),
           "bottom and seal":h*bottom+a["removed_bands"]*literal,
           "net I":(a["alloc_saved"]-a["reused"])*i_slot}
        fold="fold" in rule
        steps=I+(G if rule=="end_catch" else 0)
        d={**fixed,"G ends and widths":G*(11 if fold else 9)*u,
           "ordered lookup":steps*(14+(rule=="end_scaled")*5)*u,
           "I delay and previous":I*6*u,"choice and trims":miss*a["test_equal"],
           "residual width":(a["keep_G"]+a["keep_I"])*13*u,
           "terminal start and end":t*32*u,"joint width and claims":j*8*u,
           "new state":S*4*u,"guide data":cache(rule.replace("end_fold","next") if fold else "guarded"),
           "chain":steps*.3}
        if defer:
            c["net G"]=a["removed_G"]*g_slot
            d["G placement"]=G*7*u+miss*a["deferred"]
        else:
            d["incident G"]=a["G_patches"]*11*u
        if rule=="end_catch":
            d["catch decisions"]=.35*miss*G
        if fold:
            d["address check"]=j*6*u
        price(key,title,c,d,"Two adjacent trims may leave a residual on a single G or I")


def full():
    # P43–45. Common merges are supplied at birth, and require a
    # joint ordered traversal across the positive G and I endpoints.
    for key,rule,title in [
        ("X71","gi","Intersect every empty pair using two monotone gap iterators"),
        ("X72","aligned_gi","Claim only overlaps sharing one or both ends on the full merge"),
        ("X73","contained","Also retire entire positive strips inside opposite gaps"),
        ("X74","disjoint","Precontract both higher disjoint sides and all empty encounters"),
        ("X75","gi_GS","Claim every GI plus G against higher disjoint S"),
        ("X76","gi_SI","Claim every GI plus higher disjoint S against I"),
        ("X77","aligned_both","Combine one-end alignment with both disjoint sides"),
        ("X78","bare_GS","Skip a higher G against S during placement and leave all GI"),
        ("X79","bare_SI","Use only the directly visible higher S against I, leaving GI"),
        ("X80","bare_both","Apply both disjoint one-empty rules without common literals"),
    ]:
        cnt=values("P44/summary",rule=rule,layout="D")
        ng=cnt["GI"]
        side=cnt["GS"]+cnt["SI"]
        aligned=rule.startswith("aligned")
        a=values("P45/summary",rule="aligned" if aligned else "gi")
        j=a["extend"] if ng else 0
        t=ng-j
        # P44 counted the unmerged nodes. Retired cells may be S or either
        # polarity. Credit the lesser rate on net, after claim splitting.
        saved=886466-cnt["nodes"]+j
        c={"elim":mean("P44/summary","saved",rule=rule),
           "bottom and seal":j*bottom+(a["removed"] if j else 0)*literal,
           "initial slots":max(saved,0)*i_slot}
        scans=(I+G if ng else 0)+(S+I if cnt["SI"] else 0)+(S+G if cnt["GS"] else 0)
        cut=.5*side if rule!="contained" else 0
        d={**fixed,"discover and compare":scans*15*u,
           "interval overlap decisions":scans*.32*miss,
           "intersection pieces":ng*19*u,"common tails":(j*8+t*15)*u,
           "merge and locate":side*31*u,"one-side split and link":cut*32*u,
           "net added cells":max(-saved,0)*i_slot,
           "state":S*5*u,"ordered read":scans*.78}
        if side and rule!="contained":
            d["partial guards"]=side*(10*u+.23*miss)
        price(key,title,c,d,"Must track original width, full words, positive boundaries and ordered tape",
              max(saved,0)*(g_slot-i_slot))


def main(out):
    exact()
    other_keys()
    adjacent()
    full()
    assert len(p.items)==41
    p.render(out)
    f=out/"ledger.json"
    d=json.loads(f.read_text())
    d["round7"]=dict(prior=prior,reference=p.base,unit=unit,common=fixed,
                     bottom_advance=bottom,literal=literal,issue_I=i_slot,issue_G=g_slot)
    f.write_text(json.dumps(d,indent=2)+"\n")
    f=out/"prices.md"
    f.write_text(f.read_text().replace("# Prices on the direct route",
                 "# Round 7 · common terminals over F03").replace("125.757 ms",f"{p.base:.3f} ms (projected F03)"))


if __name__=="__main__":
    main(Path(sys.argv[1]))
