"""Mini out-of-order price: 4 slots/cycle, 224 ROB (fused), 97 RS (unfused), 8 ports, Coffee Lake latencies.
An instruction = (slots, [uop=(ports, lat, srcs, dst)...]). Program order; registers by name; memory deps only via named vars."""
import random,sys
P06=(0,6);P15=(1,5);P01=(0,1);P0156=(0,1,5,6);LD=(2,3);P5=(5,);P0=(0,);P1=(1,);P015=(0,1,5);STA=(2,3,7);STD=(4,)
def sim(prog,seed=1,restart=15,rs_max=97,rob_max=224,issue=4):
    # prog: list of instr dict
    n=len(prog); ready={} # reg -> uop id
    done=[] # completion time per uop
    uops=[] # (ports,lat,deps)
    ready_time={}
    # event loop
    pc=0; cyc=0; rob=[] ; robslots=0; rs=[]; portload=[0]*8
    comp={}
    regw={}
    uid=0; retire_ptr=0
    rob=[] # list of (slots,[uids])
    head=0; block_until=None; blocked_on=None
    finish_marks={}
    while pc<n or head<len(rob):
        # retire
        r=4
        while head<len(rob) and r>0:
            sl,us=rob[head]
            if all(u in comp and comp[u]<=cyc for u in us):
                head+=1; robslots-=sl; r-=max(1,sl)
            else: break
        # dispatch: oldest first per port
        used=set(); keep=[]
        for item in rs:
            u,port,lat,deps=item
            if port in used: keep.append(item); continue
            ok=True
            for d in deps:
                if d not in comp or comp[d]>cyc: ok=False;break
            if ok:
                used.add(port); comp[u]=cyc+lat; portload[port]-=1
            else: keep.append(item)
        rs=keep
        # issue
        if blocked_on is not None:
            if blocked_on in comp and comp[blocked_on]+restart<=cyc: blocked_on=None
        s=issue
        while pc<n and s>0 and blocked_on is None:
            ins=prog[pc]
            sl=ins[0]
            if sl>s and s<issue: break
            if robslots+sl>rob_max or len(rs)+len(ins[1])>rs_max: break
            us=[]; local={}
            for ports,lat,srcs,dst in ins[1]:
                deps=[]
                for x in srcs:
                    if x in local: deps.append(local[x])
                    elif x in regw: deps.append(regw[x])
                p=min(ports,key=lambda q:(portload[q],q))
                portload[p]+=1
                rs.append((uid,p,lat,deps)); us.append(uid)
                if dst: local[dst]=uid
                last=uid; uid+=1
            for k,v in local.items():
                if not k.startswith('%'): regw[k]=v
            if ins[2:] and ins[2]=='mark': finish_marks[pc]=cyc
            if ins[2:] and ins[2]=='miss': blocked_on=last
            rob.append((sl,us)); robslots+=sl; s-=sl; pc+=1
        cyc+=1
        if cyc>5_000_000: raise SystemExit('stuck')
    return cyc
# instruction helpers
def alu(d,*s,p=P0156,l=1): return (1,[(p,l,s,d)])
def mov(d,s): return ('mov',d,s)
def ld(d,*s,lat=5): return (1,[(LD,lat,s,d)])
def st(*s): return (1,[(STA,1,s[:-1],None),(STD,1,s[-1:],None)])
def ldop(d,ports,l,addr,*s,slots=2,lat=5): return (slots,[(LD,lat,addr,'%t'),(ports,l,('%t',)+s,d)])
