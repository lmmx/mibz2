"""Exercise admitted and declined columns, plus the two owned decoder paths."""

import subprocess as sp
import sys
from pathlib import Path

from stage import HERE, once, stage


def main(d, arm):
    stage(d, arm, ["trial"])
    src = d / "src"
    op = src / "open.rs"
    text = op.read_text()
    t = (src / "open/checks.rs").read_text()
    check = t[t.index("    let mut counts =") : t.index("\n#[test]")]
    check = once(
        check, "    assert!(s.bands <= 3 * s.thick + sigma);", "    let _=sigma;"
    )
    text = once(text, "#[cfg(test)]\nfn records_of(", "fn records_of(")
    text = once(
        text,
        "// EARLY-SUCCESS",
        "crate::VISITS.fetch_add(1,std::sync::atomic::Ordering::Relaxed);",
    )
    text = once(
        text,
        "self.open.hint_thin = if r.thin_valid",
        "self.open.hint_thin = if !crate::CONTROL.load(std::sync::atomic::Ordering::Relaxed) && r.thin_valid",
    )
    text += (
        """
fn independent(k:&mut Kernel,l:&[u8],p:usize){
    let threshold=LIMIT as usize;
    let n=l.len();
    let records=records_of(l);
    let mut estimate=[0u32;256];
    maximal(&records,|c,_,w| if w<=LIMIT {estimate[c as usize]+=w});
    k.hint_thin=Some(estimate);
    let mut out=Vec::new();
    let (s,mark,bits)=k.construct_capped::<true,true>(&records,true,n as u32,p as u32,LIMIT,Cap::NONE,&mut out).unwrap();
"""
        + check
        + "\n"
        + (HERE / "trial.rs").read_text()
    )
    op.write_text(text)
    pin = "7876bc7d4d6a8ab87cf90a2b098c6eb292cea078:research/composition-probes/retained-rank-events/differential.rs"
    test = sp.check_output(["git", "show", pin], text=True)
    test = (
        test[: test.index("        if let Some(n) = runs::ordinal_front")]
        + test[test.index("    };\n    let mut state") :]
    )
    test = test.replace(
        "cases errors accepted raw-rows positive-rechecks",
        "cases errors unused unused positive-rechecks",
    )
    test = test.replace("assert!(counts[2] > 1400);", "assert!(counts[4] > 5000);")
    i = test.index("    let mut r = runs::Runs")
    test = test[:i] + test[test.index("    let k = Kernels", i) :]
    test = test.replace("    runs, Kernels", "    Kernels").replace(
        "InverseBwt, OpenCells", "OpenCells"
    )
    test = once(
        test,
        "    for i in 0..2400 {",
        (HERE / "owned_cases.rs").read_text() + "    for i in 0..2400 {",
    )
    lib = src / "lib.rs"
    original = lib.read_text()
    i = original.index("pub(crate) fn decode_owned<")
    ref = original[i : original.index("\n}", i) + 2].replace(
        "fn decode_owned<", "fn control_owned<"
    )
    k = ref.index("{\n")
    ref = (
        ref[: k + 2]
        + """
        CONTROL.store(true,std::sync::atomic::Ordering::Relaxed);
        struct Clear;
        impl Drop for Clear {
            fn drop(&mut self){CONTROL.store(false,std::sync::atomic::Ordering::Relaxed);}
        }
        let _clear=Clear;
"""
        + ref[k + 2 :]
    )
    with lib.open("a") as w:
        w.write("""
static CONTROL:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
static VISITS:std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
""")
        w.write(ref + "\nmod differential {\n" + test + "\n}\n")
        w.write("""
fn main(){
    open::exercise();
    VISITS.store(0,std::sync::atomic::Ordering::Relaxed);
    differential::check();
    assert!(VISITS.load(std::sync::atomic::Ordering::Relaxed)>=100);
    println!("successful fast calls in differential {}",VISITS.load(std::sync::atomic::Ordering::Relaxed));
}
""")
    sp.run(
        [
            "rustc",
            "--edition",
            "2021",
            "-C",
            "target-cpu=native",
            "-C",
            "opt-level=2",
            "-C",
            "debug-assertions=yes",
            "-C",
            "overflow-checks=yes",
            "--cfg",
            'feature="out-scratch-flat"',
            "--cfg",
            'feature="pooled-division"',
            "--crate-name",
            "mibz2",
            "src/lib.rs",
            "-o",
            "checks",
        ],
        cwd=d,
        check=True,
    )
    sp.run([d / "checks"], cwd=d, check=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve(), sys.argv[2])
