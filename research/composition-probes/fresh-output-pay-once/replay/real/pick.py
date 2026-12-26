# excerpt of the shipped corpus: 4 heavy blocks to grow buffers, then every 4th full block with the short blocks that follow it
import csv,re,sys,bz2,hashlib
R='/home/user/mibz2/'; A=sys.argv[1]
d=open(R+'corpora/wikidata.bz2','rb').read(); b=bin(int.from_bytes(d,'big'))[2:].zfill(len(d)*8)
m=format(0x314159265359,'048b'); e=format(0x177245385090,'048b')
p=[x.start() for x in re.finditer(m,b)]; q=[x.start() for x in re.finditer(e,b)]
z=sorted(p+q)+[len(b)]; nxt={z[i]:z[i+1] for i in range(len(z)-1)}
r=list(csv.DictReader(open(R+'research/cost-map/results/block-costs.tsv'),delimiter='\t'))
full=[i for i,x in enumerate(r) if x['is_open']=='1']
def top(k): return max(full,key=lambda i:int(r[i][k]))
warm=[]
for k in('m','final_nodes','num_pages','strips'):
    t=top(k); warm.append(t)
sel=[]
for j in range(1,len(full),4):
    i=full[j]; sel.append(i)
    while i+1<len(r) and r[i+1]['is_open']!='1': i+=1; sel.append(i)
al=warm+sel; al=al if len(al) else al
out='BZh9'.encode(); bits=''.join(format(c,'08b') for c in out); crc=0
bits=[bits]
for i in al:
    s=b[p[i]:nxt[p[i]]]; bits.append(s); c=int(s[48:80],2); crc=((crc<<1|crc>>31)&0xffffffff)^c
bits.append(e+format(crc,'032b')); s=''.join(bits); s+='0'*(-len(s)%8)
raw=int(s,2).to_bytes(len(s)//8,'big'); o=bz2.decompress(raw)
open(A+'/ex.bz2','wb').write(raw); print(len(warm),len(sel),len(raw),len(o))
sf=[i for i in sel if r[i]['is_open']=='1']
for k in('m','final_nodes','num_pages','strips','huff_syms','mtf_runs'):
    print(k,'all',sum(int(r[i][k]) for i in full)/len(full),'sample',sum(int(r[i][k]) for i in sf)/len(sf))
print('compressed all',sum((nxt[p[i]]-p[i])/8 for i in full)/len(full),'sample',sum((nxt[p[i]]-p[i])/8 for i in sf)/len(sf))
import json; json.dump({'warm':warm,'sel':sel,'full':full,'seq':[int(x['is_open']) for x in r],'len':len(o)},open(A+'/ex.json','w'))
