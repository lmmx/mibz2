"""Same OSF, directly form eager lists, carry short-lived tails separately."""
from pathlib import Path
here=Path(__file__).parent
def extras_v2(s,m):
    return s+(here/"order.rs").read_text(),m
def specialize(fast):
    form=fast.index("        e.node(0, 0);")
    end=fast.index("        let (mut remaining, mut steps)",form)
    repl="""
        e.nodes=ordered_form(strips_raw,image_order,n,e.a,most)? as u32;
        stats.open_nodes=e.nodes as usize-1; let widest=0;
"""
    return fast[:form]+repl+fast[end:]
def profile(p):
    head=p.index("            for trial in 1..")
    tail=p.index("                assert!(candidate.is_some()",head)
    code=p[head:tail]
    n=code.split("..")[1].split("{")[0]
    code=code.replace("for trial in 1.."+n+"{","""let mut other=Kernel::default();
            other.edges.resize(self.edges.len(),0x5555aaaa);
            let mut v=vec![0;scratch_out.len()];
            let num="""+n+""";
            let rr=std::env::var("ROUNDS").ok().map(|s|s.parse::<usize>().unwrap()).unwrap_or(1);
            for i in 0..num*rr{
                let round=i/num;
                let trial=((if round%2==0{i%num}else{num-1-i%num})+ns+round*7)%num;
                other.bands.clear();
                other.spelling.clear();
                """)
    code=code.replace("                let mut other=Kernel::default();\n                other.edges.resize(self.edges.len(),0x5555aaaa);","")
    code=code.replace("                let mut v=vec![0;scratch_out.len()];","                let prev=crate::tap::get();")
    code+="""
                let z=crate::tap::get();
                eprintln!("P {ns} {round} {trial} {} {} {} {}",z[0]-prev[0],z[1]-prev[1],z[2]-prev[2],z[3]-prev[3]);
"""
    return p[:head]+code+p[tail:]
def bind(p):
    p=p.replace("body=", "body=",1)
    p=p.replace("fast=once(fast,","fast=specialize(fast)\nfast=once(fast,")
    p=p.replace("f.write_text(s)","f.write_text(profile(s))",1)
    return p

base=(here/"eager_patch.py").read_text()
base=base.replace("def extras(s,m):return s,m","extras=extras_v2")
base=base.replace("def extras", "def extras")
base=base.replace("def add_fast():","def add_fast():")
base=base.replace("    source=source.replace(\"fn induced_fast", "    source=bind(source)\n    source=source.replace(\"fn induced_fast")
exec(compile(base,str(here/"eager_patch.py"),"exec"))

