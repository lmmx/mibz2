import subprocess,sys,re,os
from concurrent.futures import ThreadPoolExecutor
P='/tmp/cfe/wave1/calibrate/'
REC={'rw':{'W1':(.9985,1.0149),'W2':None,'W4':(.9987,1.0123),'W4a':(.9962,1.0064),'W4b':None,'W4o':(.9740,.9729),'V6':(.99,1.0)},
 'ju':{'O1':(.841,.853),'O2':(.538,.533),'D1':(.386,.383),'D2':(.481,.472),'D4':(.619,.614),'P0':(1.545,1.543),'P':(1.912,1.917)},
 'fx':{'F60':(1.0331,1.0367),'G60':(1.0432,1.0595),'G2000':(1.5857,1.6163)},
 'st':{'S1':(1.0635,1.0398),'S2':(1.0665,1.0398),'D1':(.9619,.9434),'Ab':(.0807,.0734),'Sb':(.1154,.0986)},
 'rk':{'A2':(1.0064,.9961),'C':(.9977,.9790),'M':(.9985,.9450),'CM':(.9841,.9366),'T':(.9503,.9444),'CT':(.9305,.9238),'MT':(.9540,.9385),'CMT':(.9257,.9168)}}
cfgs=[x.split('+') for x in sys.argv[2:]] if len(sys.argv)>2 else [['issue=4'],['two=1'],['glc=1']]
only=sys.argv[1].split(',')
def sim(f,c):
    o=subprocess.run([P+'t-sim2/release/sim',P+'runs/'+f+'.t',*c],capture_output=True,text=True).stdout
    r=[list(map(int,re.split(r'[\s|\[\],]+',re.sub(r'\d+\.\d+','0',l.strip()).replace('|',' '))[:3])) for l in o.splitlines() if re.match(r'\s+\d+\s+\d+\s+\d+',l)]
    ks=[x for x in o.splitlines() if re.match(r'\s+\d+\s+\d+\s+\d+',x)]
    out=[]
    for x in ks:
        q=x.split()
        if int(q[0])<100: out.append((int(q[1]),int(q[2]),int(q[3]),int(q[5])))
    return out
for g in only:
    arms=['A']+list(REC[g])
    arms=[a for a in arms if os.path.exists(P+'runs/%s-%s.t'%(g,a))]
    with ThreadPoolExecutor(4) as ex:
        R={(a,i):ex.submit(sim,'%s-%s'%(g,a),c) for a in arms for i,c in enumerate(cfgs)}
        R={k:v.result() for k,v in R.items()}
    print(g,'configs',[' '.join(c) for c in cfgs])
    b=[sum(x[0] for x in R['A',i]) for i in range(len(cfgs))]
    ins=[sum(x[k] for x in R['A',0]) for k in (1,2,3)]
    print('A   cycles',b,'insts slots miss',ins)
    for a in arms[1:]:
        print('%-4s'%a,'recorded',REC[g].get(a),' model',' '.join('%.4f'%(sum(x[0] for x in R[a,i])/b[i]) for i in range(len(cfgs))),
          ' insts %.3f slots %.3f miss %.3f'%tuple(sum(x[k] for x in R[a,0])/ins[k-1] for k in (1,2,3)), ' by block', ' '.join('%.3f'%(x[0]/y[0]) for x,y in zip(R[a,1 if len(cfgs)>1 else 0],R['A',1 if len(cfgs)>1 else 0])))
