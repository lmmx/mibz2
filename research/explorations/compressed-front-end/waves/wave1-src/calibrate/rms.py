import re,sys,math
g=None;E={}
for l in open(sys.argv[1]):
    m=re.match(r'(\w+) configs (.*)',l)
    if m: g=m[1]; cfg=eval(m[2]); continue
    m=re.match(r'(\S+)\s+recorded \(([\d.]+), ([\d.]+)\)\s+model ([\d. ]+?)\s+slots',l)
    if not m or m[1] in('Ab','Sb'): continue
    r=math.sqrt(float(m[2])*float(m[3])); v=list(map(float,m[4].split()))
    for i,x in enumerate(v): E.setdefault(i,{}).setdefault(g,[]).append(math.log(x/r))
for i,c in enumerate(cfg):
    a=[x for g in E[i].values() for x in g]
    f=lambda a: 'rms %4.1f%% mean %+5.1f%%'%(100*math.sqrt(sum(x*x for x in a)/len(a)),100*sum(a)/len(a))
    print('%-26s'%c,' | '.join(k+' '+f(v) for k,v in E[i].items()),'| all',f(a))
