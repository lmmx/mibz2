"""Build two independent checks in disposable copies of the measured source."""
from pathlib import Path
import shutil
import subprocess as sp
import sys

h = Path(__file__).resolve().parent
repo = Path(sp.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
path = Path(sys.argv[1]).resolve()
out = Path(sys.argv[2]).resolve()
out.mkdir(parents=True, exist_ok=True)
sha = "f2651ea66d45014476ac1e5f5ae7d8033314ce00"
pin = "d161dbf1e24a14a40f46b3f10a1ba6832af7ba37"
for mode in ["unit","trial"]:
    d = out/mode
    src = d/"src"
    shutil.copytree(path/"src",src,dirs_exist_ok=True)
    f=src/"open/endpoint/out_scratch_flat.rs"
    if mode=="unit":
        # Retain the existing tests, including the natural guard and fallback
        # sizes. Extra all-port tests grant only the scratch space that very
        # small columns normally lack, so that those columns exercise reduction.
        raw=sp.check_output(["git","-C",str(repo),"archive",sha,"Cargo.toml","Cargo.lock",
                             "tests","examples","benches"])
        sp.run(["tar","-xC",d],input=raw,check=True)
        checks=src/"open/checks.rs"
        with checks.open("a") as w:
            w.write((h/"oracle.rs").read_text())
        with (src/"lib.rs").open("a") as w:
            w.write("""
#[cfg(test)]
static ROOM: std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
""")
        key="self.induced_pop(ns, n, thin, stats, most, scratch_out)"
        code=f.read_text()
        assert code.count(key)==1
        f.write_text(code.replace(key,"""{
        #[cfg(test)]
        if crate::ROOM.load(std::sync::atomic::Ordering::Relaxed){
            let mut spare=[0x9bu8; 8192];
            return self.induced_pop(ns,n,thin,stats,most,&mut spare).unwrap();
        }
        """+key+"}"))
        tests=["open::", "pooled::parallel_copy::", "whole::"] if "focus" in sys.argv[3:] else []
        sp.run(["taskset","-c","0-3","cargo","test","--lib","--locked","--offline","--config",
                "profile.test.opt-level=2","--",*tests,"--test-threads=1"],cwd=d,check=True)
    else:
        small = pin+":research/composition-probes/strip-stream-split/differential.rs"
        test=sp.check_output(["git","-C",str(repo),"show",small],text=True)
        # Switch only the narrow call between the original and the changed code.
        test=test[:test.index("        if let Some(n) = runs::split_front")]+test[test.index("    };\n    let mut state"):]
        test=test.replace("cases errors accepted raw-rows positive-rechecks","cases errors unused unused positive-rechecks")
        test=test.replace("assert!(counts[2] > 5000);","assert!(counts[4] > 5000);")
        i=test.index("    let mut r = runs::Runs")
        test=test[:i]+test[test.index("    let k = Kernels",i):]
        test=test.replace("    runs, Kernels","    Kernels").replace("InverseBwt, OpenCells","OpenCells")
        key="self.induced_pop(ns, n, thin, stats, most, scratch_out)"
        code=f.read_text()
        assert code.count(key)==1
        f.write_text(code.replace(key,"""if crate::CONTROL.load(std::sync::atomic::Ordering::Relaxed){
            self.induced_out_scratch_flat_with::<Narrow>(ns, n, thin, stats, most, scratch_out)
        }else{"""+key+"}"))
        lib=src/"lib.rs"
        original=lib.read_text()
        i=original.index("pub(crate) fn decode_owned<")
        ref=original[i:original.index("\n}",i)+2].replace("fn decode_owned<","fn control_owned<")
        k=ref.index("{\n")
        ref=ref[:k+2]+"""
        CONTROL.store(true,std::sync::atomic::Ordering::Relaxed);
        struct Clear;
        impl Drop for Clear {
            fn drop(&mut self){CONTROL.store(false,std::sync::atomic::Ordering::Relaxed);}
        }
        let _clear=Clear;
"""+ref[k+2:]
        with lib.open("a") as w:
            w.write("\nstatic CONTROL:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);\n")
            w.write(ref+"\nmod differential {\n"+test+"\n}\nfn main(){differential::check()}\n")
        sp.run(["rustc","--edition","2021","-C","target-cpu=native","-C","opt-level=2",
                "-C","debug-assertions=yes","-C","overflow-checks=yes",
                "--cfg",'feature="out-scratch-flat"',"--crate-name","mibz2","src/lib.rs","-o","checks"],cwd=d,check=True)
        sp.run([d/"checks"],cwd=d,check=True)
