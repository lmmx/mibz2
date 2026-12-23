import glob,os,statistics as st,sys
D={}
for g in sorted(glob.glob(sys.argv[1]+'/*.tsv')):
    r=[l.rstrip('\n').split('\t') for l in open(g)]
    if r: D[os.path.basename(g)[:-4]]=[(int(x[0]),int(x[1]),int(x[2])/9e5,x[3],x[4],*map(float,x[5:9])) for x in r]
ch=[]
for f,R in D.items():
    s=[sum(x[k] for x in R if x[1]>=65536) for k in(5,6,7,8)]
    c=[x for x in R if x[1]>=65536 and x[3]!='program' and x[2]>0]
    ch+=[(x[7]/x[5],x[8]/x[5],f,x[0],round(x[2],3),x[3],x[4],x[5],x[7]) for x in c]
    print('%-7s blocks %4d changed %2d  A/A %.3f  C(once,0.30) %.4f  D(once) %.4f'%(f,sum(x[1]>=65536 for x in R),len(c),s[1]/s[0],s[2]/s[0],s[3]/s[0]))
for lab,x in(('outside Wikidata',[c for c in ch if not c[2].startswith('wd-')]),('Wikidata',[c for c in ch if c[2].startswith('wd-')])):
    if x: print(lab,'changed',len(x),'C median %.3f worst %.3f sum %.1f->%.1f'%(st.median(c[0] for c in x),max(c[0] for c in x),sum(c[7] for c in x),sum(c[8] for c in x)))
    for c in sorted(x): print('   C %.3f D %.3f %-7s blk %4d m/n %.3f %s->%s'%c[:7])
