// Use only the unpacked crate. The topology override is a doc-hidden test facility.
// No throughput or physical processor model can be inferred from these numbers.
use mibz2::{parallel::*, Kernels, StreamDecoder};
fn main() {
    let k = Kernels::detect();
    let shared = Machine::of(10, 2, 20 << 20);
    let mut unknown = shared.clone();
    unknown.quota = Quota::Unknown;
    let mut limited = shared.clone();
    limited.quota = Quota::Cpus(10.0);
    assert!(k.avx2() && k.clmul(), "needs the measured instruction sets");
    println!("Simulated topology via Machine::of(10, 2, 20 << 20), actual detected kernels");
    println!("shape request plan trimmed stream_threads window memory_background whole_gate");
    for (shape, counts) in [
        ("shared", &[1, 2, 3, 4, 7, 8, 9, 10, 11, 12, 20][..]),
        ("pinned", &[1, 2, 3, 4, 5, 6, 8, 10]),
        ("quota", &[10]), ("unknown", &[10]), ("scalar", &[10])
    ] {
        for &t in counts {
            let m = match shape {
                "pinned" => shared.clone().pinned(t),
                "quota" => limited.clone(),
                "unknown" => unknown.clone(),
                _ => shared.clone()
            };
            let kernels = if shape=="scalar" {Kernels::scalar()} else {k};
            with_machine(m.clone(), || {
                let plan=Plan::for_threads(t);
                let trim=trimmed(t,plan,kernels,&m);
                let mem=pool_workers(t,kernels,&m);
                let gate=whole_output_workers(t,kernels,&m);
                let d=StreamDecoder::new(t,4*t,kernels);
                println!("{shape} {t} {plan:?} {trim:?} {} {} {mem:?} {gate:?}",d.threads(),d.window());
                match (shape,t) {
                    ("shared",10) => assert_eq!((d.threads(),d.window(),mem,gate),(6,24,Some(9),Some(10))),
                    ("shared",12) => assert_eq!((d.threads(),d.window(),mem,gate),(7,28,Some(9),Some(10))),
                    ("pinned",1) => assert_eq!((mem,gate),(Some(0),None)),
                    ("shared",2 | 3) => assert_eq!(mem,Some(t)),
                    ("shared",4 | 7) => assert!(mem.is_none()),
                    ("quota" | "unknown" | "scalar",_) => assert_eq!((trim,mem,gate),(None,None,None)),
                    _ => {}
                }
                d.close();
            });
        }
    }
}
