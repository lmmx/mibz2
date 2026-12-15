"""Add independent B numbering, carried residuals and two threaded loops."""
from pathlib import Path

here=Path(__file__).parent
source=(here/"split_patch.py").read_text()
source=source.replace("def specials():\n    return []",'''def specials():
    for kind,flag in [(4,False),(4,True),(5,False),(5,True),(6,False),(6,True),(7,False)]:
        choices.append(f"self.induced_v::<{kind},{str(flag).lower()}>(ns, n, thin, stats, most, scratch_out)")
    return ((here/"active.rs").read_text()+flipped(), """
      else if M==4{tail_regs::<SKIP>(a,x,y,h,n,&mut tape,&mut stats.steps)?}
      else if M==5{threaded::<false,SKIP>(a,x,y,h,n,&mut tape,&mut stats.steps)?}
      else if M==6{threaded::<true,SKIP>(a,x,y,h,n,&mut tape,&mut stats.steps)?}
      else if M==7{dual_raw(a,x,y,h,n,&mut tape,&mut stats.steps)?}
    ""","")
''')
source=source.replace("=if M==0||M==3{hole_form","=if M==6||M==7{flip_form(strips_raw,image_order,n,a,rest)?}else if M==0||M==3||M>=4{hole_form")
source=source.replace("=if M==0||M==3{hole_release","=if M==6||M==7{direct_bottom(a,x,y,h,stats.retained as u32)}else if M==0||M==3||M>=4{hole_release")

def flipped():
    names=(here/"hole.rs").read_text()
    a=names.index("fn hole_form(")
    b=names.index("// Follow B",a)
    src=names[a:b]
    src=once(src,"fn hole_form(","fn flip_form(")
    src=once(src,"fn hole_reduce(","fn dual_raw(")
    src=once(src,"tape.put(a[x][3], a[y][3])","tape.put(a[y][3], a[x][3])")
    src=src.replace("s.to","s.temp").replace("s.from","s.to").replace("s.temp","s.from")
    src=once(src,"for &j in order {\n        let i = j as usize;","for i in 0..order.len() {")
    src=once(src,"for (i, sw) in raw.chunks_exact(3).enumerate() {","for &j in order { let i=j as usize; let sw=&raw[3*i..3*i+3];")
    return src

exec(compile(source,str(here/"split_patch.py"),"exec"))

