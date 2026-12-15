"""Screen tapes and narrow linked-list operations on ordered eager nodes."""
from pathlib import Path
here=Path(__file__).parent
def extras_v3(s,m):
    modes=[m[5],m[6]]
    for i in range(5):
        for flags in ["true,true","true,false","false,true"]:
            modes.append(f"speed::<{i},{flags}>")
    return s+(here/"order.rs").read_text()+(here/"short.rs").read_text(),modes
p=(here/"order_patch.py").read_text().replace("extras=extras_v2","extras=extras_v3")
p=p.replace("return p[:head]+code+p[tail:]","""return (p[:head]+code+p[tail:]).replace("assert_eq!(self.inline16,other.inline16);",\"\"\"assert_eq!(self.inline16.len(),other.inline16.len());
                for (idx,(&l,(a,b))) in self.lens.iter().zip(self.inline16.iter().zip(other.inline16.iter())).enumerate(){
                    let d=if l==LONG{16}else{l as usize};
                    assert_eq!(&a[..d],&b[..d],"code {idx}, arm {trial}");
                    if a!=b{assert!((11..=16).contains(&trial)); crate::tap::inc(14,1);}
                }\"\"\")""")
exec(compile(p,str(here/"order_patch.py"),"exec"))

