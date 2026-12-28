import csv,sys,os
R='/home/user/mibz2/target/cfe-wt4/research/explorations/compressed-front-end/join/results/'
F='/home/user/mibz2/target/cfe-fused/meter/'
def rd(p):
    d={}
    for r in csv.DictReader(open(p),delimiter='\t'):
        s,c,part=r['set/cache/blocks'].split('/')
        e=d.setdefault((s,c),{}).setdefault(r['stage'],{})
        d.setdefault('parts',{}).setdefault((s,c),set()).add(part)
        for k,v in r.items():
            if k not in('set/cache/blocks','stage'): e[k]=e.get(k,0)+int(v)
    return d
a=rd(R+'S/counts.tsv')
FULL={'wikidata':233,'h06':136}
U=lambda e:e.get('Ir',0)/4+14*(e.get('Bcm',0)+e.get('Bim',0))+e.get('D1mr',0)+e.get('D1mw',0)+4*(e.get('DLmr',0)+e.get('DLmw',0))+8*e.get('I1mr',0)
for arm in ('FUSED','FIN'):
    if not os.path.exists(F+arm+'/counts.tsv'): continue
    b=rd(F+arm+'/counts.tsv')
    for key in a:
        if key=='parts' or key not in b: continue
        if a['parts'][key]!=b['parts'][key]: print(arm,key,'parts differ',len(a['parts'][key]),len(b['parts'][key])); continue
        A={k:sum(e.get(k,0) for e in a[key].values()) for k in ('Ir','Bcm','Bim','D1mr','D1mw','DLmr','DLmw','I1mr')}
        B={k:sum(e.get(k,0) for e in b[key].values()) for k in A}
        n=FULL.get(key[0],None)
        print(arm,key,'U %.4f'%(U(B)/U(A)),'Ir %.4f'%(B['Ir']/A['Ir']),'misp %.4f'%((B['Bcm']+B['Bim'])/(A['Bcm']+A['Bim'])) if A['Bcm'] else '','DL %.4f'%((B['DLmr']+B['DLmw'])/(A['DLmr']+A['DLmw'])), '' if not n else 'saved a full block, k: U %.0f Ir %.0f misp %.2f DL %+.2f'%((U(A)-U(B))/n/1e3,(A['Ir']-B['Ir'])/n/1e3,(A['Bcm']+A['Bim']-B['Bcm']-B['Bim'])/n/1e3,(A['DLmr']+A['DLmw']-B['DLmr']-B['DLmw'])/n/1e3))
        if n and key[1]=='256k':
            for st in sorted(set(a[key])|set(b[key])):
                x,y=a[key].get(st,{}),b[key].get(st,{})
                print('    ',st,'Ir/blk k %.0f %.0f'%(x.get('Ir',0)/n/1e3,y.get('Ir',0)/n/1e3),'misp %.2f %.2f'%((x.get('Bcm',0)+x.get('Bim',0))/n/1e3,(y.get('Bcm',0)+y.get('Bim',0))/n/1e3),'DL %.2f %.2f'%((x.get('DLmr',0)+x.get('DLmw',0))/n/1e3,(y.get('DLmr',0)+y.get('DLmw',0))/n/1e3))
