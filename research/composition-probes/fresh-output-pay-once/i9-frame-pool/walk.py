import json,sys,re
pat=re.compile(sys.argv[2],re.I)
def w(o,p):
    if isinstance(o,dict):
        for k,v in o.items(): w(v,p+'/'+k)
    elif isinstance(o,list):
        for i,v in enumerate(o): w(v,p+'/%d'%i)
    elif isinstance(o,str):
        for s in re.split(r'(?<=[.;])\s+',o):
            if pat.search(s): print(p[-60:],'|',s[:500])
w(json.load(open(sys.argv[1])),'')
