"""Round 8. Same X72 contacts and all observed tape and wire work carry over."""
import json,sys
from pathlib import Path
import prices as p
import round7_prices as old

prior={**old.prior,"X72":old.mean("prices7b/rank","gain_ms",key="X72")}
p.base-=prior["X72"]
p.old_anchor={k:v-prior["X72"] for k,v in p.old_anchor.items()}
S,G,I,L=old.S,old.G,old.I,old.L
u=.25
miss=14
a=old.values("P61/summary",panel="training")
calls=a["G"]
neg=a["A_low"]+a["B_low"]
geometry=old.values("P58/summary")
assert (S,G,I,L,calls,neg)==(375526,265107,245713,117,101221,376305)
read=118264+146081
assert read<=G
def floor(site,field):
    return min(float(r[field]) for r in old.rows("P57/sites",site=site))

# All credits are guest-work terms from the old main loops. We reserve
# two instructions for the declaration of live width and its maximum,
# priced again only when not cancelled by this reservation.
hide={"L decision and slot":sum(floor(k,"issue") for k in ("G_test","G_descriptor","G_zero")),
      "decision misses":floor("G_test","branches"),
      "advance loads":read*10*u}
# The descriptor can see a gap on any iteration. Keep the current
# full width work on every true one and debit zero iterations on a
# branchless write. Do not charge observations to both sides.
credit={**hide}
credit["L decision and slot"]-=2*G*u
full_S=14*S*u
lookup=5*calls*u
fixed={"entry and trailing slot":L*75,"other stage pressure":S*.24}
# The two deleted advance tests are included in the 10 instructions.
# Both branches that decide *whether* to advance remain charged to X72.
def address(mode):
    if mode in ("commit4","eager4"):
        key,field="P62/delta","U"
    else:
        key,field="P60/summary","U"
    return sum(t*old.mean(key,field,mode=mode,warm=w) for w,t in [(1,.6),(0,.4)])

def add(key,title,memory,write,load,state,note,*,mask=0,pred=0,succ=0,schedule="zip",guards=0,raw=False,
        extra=None,bonus=None,misses=0,delayed=False,quad=False):
    c={**credit}
    d={**fixed,"guide issue":S*write*u,"advance issue":read*load*u,
       "state at F":S*state*u,"dependent source":pred*G,
       "exceptions":guards,"decision misses":miss*misses}
    if schedule=="zip":
        c["S guard"]=S*3*u
        d["S stride"]=S*.9*u
    sched=schedule=="delayed"
    if sched:
        c["provisional S"]=full_S
        c["splice G"]=calls*14*u
        d["late S and A predecessor"]=S*(14 if delayed else 16)*u
        d["append G"]=calls*6*u
        d["late store"]=S*.24
    if succ:
        assert not sched
        c["ordinal successor"]=lookup
        d["deduce right neighbour"]=calls*succ*u
    if mask:
        mark="G"+str(mask)
        def v(s):
            t=old.values("P58/branches",site=mark+s)
            return .7*t["scalar"]+.3*t["history"]
        n=geometry["G_words"+str(mask)]
        d["nonempty mask and refill"]=miss*(v("refill")+v("skip"))+n*9*u
        d["finish mask and loop"]=n*(5*u+.3*miss)
    if raw:
        current=old.values("P58/branches",site="shared")
        separate=[old.values("P58/branches",site=site) for site in ("init","tie","early","drain")]
        increment=.7*sum(t["scalar"] for t in separate)+.3*sum(t["history"] for t in separate)
        base=.7*current["scalar"]+.3*current["history"]
        d["raw decision"]=hide["decision misses"]*increment/base
        # Width maximum retained on the L side using the known delta.
        d["second cursor"]=S*3*u
    d["zero-slot guard"]=2*(S-G)*u
    if quad:
        d["postponed fourth word"]=G*.22
    if extra:d.update(extra)
    if bonus:c.update(bonus)
    cache=address(memory)
    if cache<0:c["address"]=-cache
    else:d["address"]=cache
    old.price(key,title,c,d,note,extra=hide["L decision and slot"]-credit["L decision and slot"])

def full():
    add("T81","Always write both raw ends and the preceding ordinal","commit3",13.5,10,1,
        "Carry high three words, unconditional width bound and speculative count",succ=2.5)
    add("T82","Form the complete positive A link with the two raw ends","commit3",14,9,1,
        "Extract its low half only at a real insertion. Handle the tail separately",succ=1)
    add("T83","Align each new G to one arena cell with ready A link and saved p","commit4",14,7.5,1.75,
        "A provisional cell can overlap future emissions. Read before reuse",succ=.5,quad=True)
    add("T84","Give every positive G a full slot but keep the conditional L write","eager4",11,7,1.5,
        "Fewer speculative stores, control unchanged",succ=.5,misses=99656,quad=True)
    add("T85","Carry both ends and a delayed full link formed by ordinal stride","commit4",13.5,7.5,1,
        "Separate trailing case. Construct p+1 only on insertion",succ=2.5)
    add("T86","Reuse first positive link words as provisional predecessors on A","commit3",14,9,1.4,
        "Existing S still needs both halves. Cannot assume a pristine left neighbour",succ=1,
        extra={"preserve modified S":calls*3*u,"delayed predecessor":S*.17},bonus={"patch":calls*2*u})
    add("T87","Keep the three-word G guide split into two ends and a parallel link","commit3",15,10,1,
        "Extra column and one more counter but paired ends are consecutive",succ=1,
        extra={"parallel stream":G*.31})
    add("T88","Drive F by a verified leading G and one poison at exhaustion","commit3",13,8,1.2,
        "Place poison outside the last live ticket or use the ordinary final advance",succ=2.5,
        extra={"poison guard":L*210,"extra address":G*.18})

def paired():
    add("H81","Pack (p,width) beside the right endpoint in the high two-word guide","commit2",12,10,1.1,
        "Restore left endpoint by subtraction. Load the two words as one checked slice",succ=2.5)
    add("H82","Keep left endpoint and pack p with width before the right comparison","commit2",12,10.5,1.1,
        "The comparison now waits for an add, same resident fields",succ=2.5,pred=.22)
    add("H83","Put p in the low half and width in the high half of the second word","commit2",12.5,9.5,1.2,
        "Shift before testing a shared start, avoid extra scale at a G insertion",succ=2)
    add("H84","Keep the absolute right endpoint with a 12-bit ordinal advance","commit2",13.5,11,1.75,
        "Verify every delta including the head, cold recovery beyond 4095",succ=2.5,guards=S*.38,pred=.25)
    add("H85","Save 8-bit common advances and escape exceptional widths and ordinals","commit2",15,11,2.5,
        "No 8-bit displacement overflows in training. Still check every displacement",guards=S*.38,pred=.28)
    add("H86","Issue adjacent endpoint pairs only when a positive G survives L","eager2",9.5,10,1,
        "Retains all old G decisions. Verify pack before any access",succ=2.5,misses=99656)
    add("H87","Encode tentative G as one pair in the high grant and shadow the bottom cursor","commit2",12,10,1,
        "Carry one prior value through each F advance. Pay its preservation around S",succ=2.5,
        extra={"bottom pressure":I*2*u})
    add("H88","Keep two-word G and publish negative low halves directly at birth","commit2",12,10,.9,
        "One read-modify-write at each previous slot. No assumption on stack placement",succ=2.5,
        bonus={"last prior movement":neg*1.75*u},extra={"old low read":neg*(u+.36),"link formation":neg*.75*u})

def compact():
    add("K81","Use a single (p,width) word in the spare header and read X at p","pwidth",9.5,13,1.5,
        "Tail uses a dedicated copy. One dependent raw 3p address per advance",succ=2.5,pred=.63)
    add("K82","Use that one word at the high end of the grant with a real trailing entry","pwidth_top",9.5,14,1.5,
        "Borrow each X including the end sentinel via a checked cold path",succ=2.5,pred=.63,guards=L*65)
    add("K83","Pre-scale by three in the ordinal field and recover p only on insertion","pwidth",10.5,12.25,1.25,
        "3p through 65532. Reciprocal multiplication on G only",succ=4,pred=.6)
    add("K84","Put a bare ordinal in each spare word and read both neighbouring strips","ordinal",7,15,1.25,
        "Handle p=0 and trailing explicitly. Additional previous raw access",succ=2.5,pred=.94,guards=L*110)
    add("K85","Store two u16 ordinals per word and read the two raw ends again","ord16",10,16,1.5,
        "Safe paired assignment must keep the other half undamaged",succ=2.5,pred=.96)
    add("K86","Share one X load with a deferred predecessor atom read on a real G","pwidth",9.5,13,2,
        "Permit early width only. Recover atoms for all other S at F",succ=2.5,pred=.63,
        bonus={"L atom":S*2*u},extra={"conditional reread":S*4*u})
    add("K87","Use an ordinal plus width and read X by a proven disjoint range","pwidth",9.5,12,1.25,
        "Prove monotonically increasing offset as part of each advance",succ=2.5,pred=.71,
        extra={"ordinal limit":G*2*u})
    add("K88","Write the ordinal and width directly into two adjacent half-columns","pwidth",12,14,1.5,
        "Separate packing and half selection on both published columns",succ=2.5,pred=.65)

def implicit():
    for k,w,l in [(16,8.5,18),(32,8,17.5),(64,7.5,17)]:
        add("M"+str(k),f"Mark every nonempty G in a {k}-ordinal mask","mask"+str(k),w,l,2,
            "Charge the lowest set bit, clearing, refill, two raw loads and ordinal base",mask=k,succ=2.5,pred=1.04)
    add("M81","Read the masks in the reverse bit direction to use count-leading-zeros","mask32",7.5,18,2,
        "Shift the word at L and remember the index of the last bit",mask=32,succ=2.5,pred=1.05)
    add("M82","Carry only a zero mask and select the next unmarked ordinal","mask64",8,17.5,2.25,
        "Mask off the short last word. Still read both raw endpoints",mask=64,succ=2.5,pred=1.04,guards=L*57)
    add("M83","Retain first and last positive bits within groups of 16","mask16",10,17,2,
        "Middle bits need all adjacent lookups. No free help from other L reads",mask=16,succ=2.5,pred=1.04)
    add("R81","Borrow every L interval on demand but install S early","raw",5.5,4,1.5,
        "Move the existing G test to F. No descriptor survives the L sweep",succ=2.5,raw=True,pred=.19)
    add("R82","On each advance also install the next A link and both S fields","late",5,4,2.25,
        "Dual frontiers. The B link may already be written, preserve it",schedule="delayed",
        raw=True,pred=.21,delayed=True)
    add("R83","Prepare the atom and width early and issue only A at the G advance","late_top",5,4,2,
        "One scattered A store per S even if the slot is otherwise complete",
        schedule="delayed",raw=True,pred=.23)
    add("R84","Unroll two adjacent forward X comparisons and retain the next start","raw",4,5,2.5,
        "Second cursor and full zero decisions. No credit for a correct speculation",succ=2.5,raw=True,pred=.19,
        extra={"final short path":L*95})
    add("R85","Consume the full S position from the borrowed stream via a cold skip loop","late",4.5,5.5,2.75,
        "No provisional links, still charge every zero and branch transfer",
        schedule="delayed",raw=True,delayed=True,pred=.34,extra={"separate loop":G*2*u})
    add("R86","Determine the next raw G by skipping a whole adjacent S stretch","raw",5.5,5,2.5,
        "An occupied stretch must be discovered. No stored index of its length",succ=2.5,raw=True,pred=.3)

def main(out):
    full()
    paired()
    compact()
    implicit()
    assert len(p.items)==36
    p.render(out)
    f=out/"ledger.json"
    d=json.loads(f.read_text())
    d["round8"]=dict(prior=prior,reference=p.base,unit=old.unit,credit=credit,initial=hide,
                     old_S=full_S,lookup=lookup,common=fixed)
    f.write_text(json.dumps(d,indent=2)+"\n")
    f=out/"prices.md"
    f.write_text(f.read_text().replace("# Prices on the direct route",
                 "# Round 8 · positive gap positions over X72").replace("125.757 ms",f"{p.base:.3f} ms (projected X72)"))
if __name__=="__main__":
    main(Path(sys.argv[1]))
