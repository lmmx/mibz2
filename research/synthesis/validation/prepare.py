# Run on the scratch copy of the cadence source.
from pathlib import Path
d=Path(__file__).resolve().parent
def change(s,a,b):
    assert s.count(a)==1,(s.count(a),a)
    return s.replace(a,b)
p=Path('bench.rs')
s=p.read_text()
s=change(s,'mod cursor;','mod cells;\nuse cells::{Adjacent,Units};\nmod cursor;')
s=change(s,'    Stock(Sheet),','    Adjacent(Adjacent,bool),\n    Units(Units,bool),\n    Stock(Sheet),')
s=change(s,'            Self::Stock(x) | Self::Edit(x) => (','''            Self::Adjacent(x,_) => (x.bank.len()+4*x.ops.len(),x.bank.capacity()+4*x.ops.capacity()),
            Self::Units(x,_) => (x.bank.len()+2*x.ops.len(),x.bank.capacity()+2*x.ops.capacity()),
            Self::Stock(x) | Self::Edit(x) => (''')
s=change(s,'const N: usize = 9;','const N: usize = 9;')
s=change(s,'"variable", "16x32", "24x32", "24x48", "32x64"','"pair", "pair_fused", "units", "units_fused", "32x64"')
i=s.index('                for (j, (w, r)) in [')
s=s[:i]+'''                let now=Instant::now();
                let (cell,_)=Ribbon::new(&pre,32,64,false);
                costs[7]+=now.elapsed();
                let now=Instant::now();
                let z=Adjacent::new(&cell);
                costs[3]+=now.elapsed();
                let now=Instant::now();
                let u=Units::new(&pre);
                let delta=now.elapsed();
                costs[5]+=delta;
                let inside=u.ops.iter().filter(|&&a|(a as usize)<u.cut).count();
                csv.push_str(&format!("{index},{m},{},{},{},{},{}\\n",u.cut,u.bank.len(),inside,u.ops.len(),delta.as_nanos()));
                add(3,Form::Adjacent(z.clone(),false));
                add(4,Form::Adjacent(z,true));
                add(5,Form::Units(u.clone(),false));
                add(6,Form::Units(u,true));
                add(7,Form::D(cell));
'''+s[s.index('                add(0, Form::Stock(raw));',i):]
s=change(s,'i,arm,n,donorBytes,donorUses,donorVolume,gaps,padded,donated,shifted,pool,commands,ns','i,n,shared,bank,hits,ops,ns')
s=change(s,'"cells.csv"','"units.csv"')
p.write_text(s)
p=Path('loan.rs')
s=p.read_text()
s=change(s,'                Form::Stock(t) if base == 0 => {','''                Form::Units(t,false)=>verified=crate::cells::render::<_,false>(t,out,base),
                Form::Units(t,true)=>verified=crate::cells::render::<_,true>(t,out,base),
                Form::Adjacent(t,false)=>verified=crate::cells::render::<_,false>(t,out,base),
                Form::Adjacent(t,true)=>verified=crate::cells::render::<_,true>(t,out,base),
                Form::Stock(t) if base == 0 => {''')
p.write_text(s)
