import subprocess,json,sys,statistics as st,random,math
S,OLD=sys.argv[1:3]; F=S+'/corpora/wikidata.bz2'
arms={'reader 0.5.35':(OLD,'reader'),'reader now':(S+'/m1/base-bin','reader'),'decode_parallel':(S+'/m1/base-bin','api'),'into':(S+'/m1/proto-bin','into')}
R={}
random.seed(1)
for r in range(8):
  for t in (1,2,3,4):
    o=list(arms); random.shuffle(o)
    for a in o:
      b,m=arms[a]
      p=subprocess.run(['taskset','-c','0-%d'%(t-1) if t>1 else '0',b,m,str(t),'4',F],capture_output=True,text=True)
      assert p.returncode==0,p.stderr
      rows=[]
      def walk(x):
        if isinstance(x,dict):
          if 'call_ms' in x: rows.append(x)
          for v in x.values(): walk(v)
        elif isinstance(x,list): [walk(v) for v in x]
      for l in p.stdout.splitlines():
        if l.startswith('{'): walk(json.loads(l))
      assert len(rows)==4,p.stdout[:300]
      h={x['hash'] for x in rows}; assert len(h)==1
      R.setdefault((t,a),[]).append((rows[0]['call_ms'],st.mean(x['call_ms']+x['free_ms'] for x in rows[1:]),h.pop()))
assert len({x[2] for v in R.values() for x in v})==1
json.dump({f'{t}|{a}':v for (t,a),v in R.items()},open(S+'/lowt.json','w'))
def ci(x,y):
  d=[math.log(a/b) for a,b in zip(x,y)]; m=st.mean(d); s=2.365*st.stdev(d)/len(d)**.5
  return '%.3f [%.3f, %.3f]'%tuple(math.exp(v) for v in(m,m-s,m+s))
for t in (1,2,3,4):
  print(t,{a:tuple(round(st.median(v[i] for v in R[t,a]),1) for i in(0,1)) for a in arms})
  L=lambda a,i:[v[i] for v in R[t,a]]
  print('   into/reader now: first',ci(L('into',0),L('reader now',0)),'later',ci(L('into',1),L('reader now',1)),'| into/old reader later',ci(L('into',1),L('reader 0.5.35',1)),'| into/decode_parallel first',ci(L('into',0),L('decode_parallel',0)))
