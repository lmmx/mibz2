from pathlib import Path
import subprocess,sys
d=Path(__file__).resolve().parent
subprocess.run([sys.executable,str(d.parent/"replication/adapt.py")],check=True)
if "control" in sys.argv:sys.exit(0)
t=Path("src/open/tour.rs")
s=t.read_text()
a=s[s.index("    pub fn direct("):s.index("\n}\n\npub(super) fn run(")]
a=a.replace("fn direct(","fn backwards(").replace("for ids in self.get() {","for &j in self.order[..self.count].iter().rev() {").replace("for &id in ids {","for &id in self.ids[j].iter().rev() {")
b=s[s.index("pub(super) fn run("):s.index("    #[cfg(audit)]")].replace("fn run(","fn back(").replace("segments.direct(","segments.backwards(")
b=b.replace("if n<65536","if !cfg!(confirm) && n<65536")
s+="\nimpl Segments {\n"+a+"\n}\n"+b+"    ok\n}\n"
t.write_text(s)
p=Path("src/open.rs")
s=p.read_text().replace("pub struct Kernel {","pub struct Kernel {\n    local:back::Tape,")
key="        let (stats, mark, bits) = self.construct_and_record::<INDUCE, QUEUE>("
assert s.count(key)==1
s=s.replace(key,'''        if INDUCE && QUEUE && injective && n>=65_536 && limit==LIMIT {
            if let Some(result)=self.backward(records,n,p,cap,out){return result}
        }
'''+key)
p.write_text(s+"\nmod back;\n")
Path("src/open/back.rs").write_text((d/"back.rs").read_text()+(d/"check.rs").read_text())
