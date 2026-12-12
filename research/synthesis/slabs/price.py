from pathlib import Path
import sys,csv,statistics as st
from collections import defaultdict
if len(sys.argv)==2:
    a=defaultdict(dict)
    for r in csv.DictReader(open(sys.argv[1])):
        i=int(r['round'])
        if i:a[i][r['arm']]=int(r['us'])
    print(len(a),'rounds excluding 0')
    assert all(g.keys()==a[1].keys() for g in a.values())
    for k in sorted(a[1],key=lambda k:st.median(g[k] for g in a.values())):
        x=[g[k]/1000 for g in a.values()]
        ref={'planes':'make','mask':'make','retain':'save','lend':'loan','make':'make','save':'make','loan':'make'}.get(k,'old')
        z=[g[k]/g[ref] for g in a.values()]
        print('%-12s %7.3f (%7.3f..%7.3f) vs %-7s %.4f %.4f..%.4f %d wins'%(k,st.median(x),min(x),max(x),ref,st.median(z),min(z),max(z),sum(v<1 for v in z)))
    sys.exit(0)
s=Path('../representatives/price.rs').read_text().replace('mod lap;', 'mod lap;\nmod slab;')
i=s.index('    let mut choices')
s=s[:i]+'''    let mut choices = ["old","make","save","loan","both","both_tag","planes","mask","retain","lend","new","new_tag"];
'''+s[s.index('    let mut order',i):]
s=s.replace('11479872326','41925775116')
s=s.replace('match arm {','''match arm {
     "mask" =>assert_eq!(slab::produce::<0,false>(&g,&s.ids,&m.h,&mut y,&mut t),c),
     "planes" =>assert_eq!(slab::produce::<0,true>(&g,&s.ids,&m.h,&mut y,&mut t),c),
     "retain" =>{assert_eq!(slab::produce::<1,false>(&g,&s.ids,&m.h,&mut y,&mut t),c);black_box(&y);},
     "lend" =>{assert_eq!(slab::produce::<2,false>(&g,&s.ids,&m.h,&mut y,&mut t),c);black_box(&t);},
     "new" =>{assert_eq!(slab::produce::<1,false>(&g,&s.ids,&table(s),&mut y,&mut t),c);packet::write(s,&y,&mut out);v=v.wrapping_add(sum(&out));},
     "new_tag" =>{assert_eq!(slab::produce::<2,false>(&g,&s.ids,&table(s),&mut y,&mut t),c);t.write(s,&mut out);v=v.wrapping_add(sum(&out));},''')
s=s.replace('matches!(arm,','matches!(arm, "new"|"new_tag"|')
Path(sys.argv[2]+'/price.rs').write_text(s)
