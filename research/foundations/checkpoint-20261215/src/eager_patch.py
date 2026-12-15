"""Stock controls, flipped carry control, eager variants with stock arena."""
from pathlib import Path
here=Path(__file__).parent
def add_fast():
    global source
    source=source.replace("call=choices[0]",'''choices=[choices[0],choices[13],choices[1]]
s+="\\n"+(here/"eager.rs").read_text()
methods=["simple::<false,false>","simple::<false,true>","group::<false,false,false>","group::<false,true,false>","group::<false,true,true>","simple::<true,false>","simple::<true,true>","group::<true,false,false>","group::<true,true,false>","group::<true,true,true>"]
s,methods=extras(s,methods)
fast=stock.replace("induced_out_scratch_flat_with<L: Links>", "induced_fast<const Z:u8>").replace("L::","Narrow::").replace("::<L>","::<Narrow>")
body="match Z {"
for z,op in enumerate(methods):
    choices.append(f"self.induced_fast::<{z}>(ns, n, thin, stats, most, scratch_out)")
    body+=f"{z}=>e.{op}(&mut remaining,&mut steps),"
body+="_=>unreachable!()}"
fast=once(fast,"e.eliminate::<false>(&mut remaining, &mut steps);",body)
s=before(s,"\\n}\\n\\nstruct FlatSliceElim",fast)
call=choices[0]''')
    source=source.replace("fn induced_fast<const Z:u8>","fn induced_fast<const Z:u8>")
def extras(s,m):return s,m
script=(here/"active_patch.py").read_text().replace("exec(compile(source,","add_fast()\nexec(compile(source,")
exec(compile(script,str(here/"active_patch.py"),"exec"))

