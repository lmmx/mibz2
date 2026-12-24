"""Run from repository root. Stage in target, leaving shipped sources intact."""
from pathlib import Path
import shutil
import subprocess

out = Path("target/terminal/src-tree")
out.mkdir(parents=True, exist_ok=True)
pin = "1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b"
src = ["src", "Cargo.toml", "Cargo.lock", "tests", "benches", "examples"]
archive = subprocess.check_output(["git", "archive", pin, *src])
subprocess.run(["tar", "-x", "-C", out], input=archive, check=True)
root = out / "src"
path = root / "open/endpoint/out_scratch_flat.rs"
code = path.read_text()


def insert(old, new):
    global code
    assert old in code, old
    code = code.replace(old, new, 1)


insert("let res = self.induced_out_scratch_flat_with::<Narrow>(",
       """let start = std::time::Instant::now();
        let res = self.induced_out_scratch_flat_with::<Narrow>(""")
insert("if res.is_none() {", """probe::elapsed(start.elapsed().as_nanos());
        let mode = probe::MODE.load(std::sync::atomic::Ordering::Relaxed);
        if mode >= 4 {
            assert!(res.is_some() && self.elim_avx2 && !stats.spirals);
            probe::record(self, mode);
        }
        if res.is_none() {""")
insert("let tape = FlatSlice::create(scratch_out)?;",
       """let mode = if rank.is_some() { probe::MODE.load(std::sync::atomic::Ordering::Relaxed) } else {0};
        let tape = FlatSlice::create(scratch_out)?;""")
insert("""                e.eliminate_plain(&mut remaining, &mut steps);
            }
            stats.steps""", """                match mode {
                   1|5 => probe::eliminate::<L,false,false>(&mut e,&mut remaining,&mut steps),
                   2 => probe::eliminate::<L,true,false>(&mut e,&mut remaining,&mut steps),
                   6 => probe::eliminate::<L,true,true>(&mut e,&mut remaining,&mut steps),
                   _ => e.eliminate_plain(&mut remaining, &mut steps),
                }
            }
            stats.steps""")
insert("let (p, wlen) = tape.get(node_word);", """let (p, mut wlen) = tape.get(node_word);
                let paired = node_word != 0 && wlen == 0;
                if paired {
                    let [(_,u),(_,v)] = probe::pair(&tape,p);
                    wlen=u+v;
                    if mode==6 {probe::band(wlen);}
                }""")
insert("spelling.extend_from_slice(tape.bytes(p, wlen));",
       """if paired {
                        for (q,len) in probe::pair(&tape,p) {
                            spelling.extend_from_slice(tape.bytes(q,len));
                        }
                    } else {
                        spelling.extend_from_slice(tape.bytes(p,wlen));
                    }""")
path.write_text(code + "\npub(crate) mod probe;\n")
shutil.copyfile(Path(__file__).with_name("probe.rs"), path.with_suffix("") / "probe.rs")
for name, nested in [("open/endpoint.rs", "out_scratch_flat"), ("open.rs", "endpoint")]:
    with (root / name).open("a") as f:
        f.write(f"\npub(crate) use {nested}::probe;\n")
with (root / "lib.rs").open("a") as f:
    f.write("\nextern crate self as mibz2;\npub use open::probe::driver;\n")
(root / "bin").mkdir(exist_ok=True)
(root / "bin/terminal.rs").write_text("fn main() { mibz2::driver(); }\n")
