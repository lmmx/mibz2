#![forbid(unsafe_code)]
// Link against the same paid library as the corresponding timing binary.
use mibz2::jump;
use std::{env, fs, path::Path};

fn main() {
    let args: Vec<_> = env::args().collect();
    let dir = Path::new(&args[1]);
    let mode = args[2].parse().unwrap();
    assert!(matches!(mode, 1 | 2 | 12));
    for case in fs::read_to_string(dir.join("list")).unwrap().lines() {
        let data = fs::read(dir.join(format!("{case}.bz2"))).unwrap();
        jump::select(0, data.len());
        let reference = mibz2::decode_parallel(&data, 4).map_err(|e| format!("{e:?}"));
        let out = dir.join(format!("{case}.raw"));
        if out.exists() {
            assert!(
                reference
                    .as_ref()
                    .is_ok_and(|v| *v == fs::read(out).unwrap()),
                "{case}"
            );
        } else {
            assert!(reference.is_err(), "{case}");
        }
        let run = |arm| {
            jump::select(arm, data.len());
            let (actual, direct) = jump::run(&data, 4);
            let actual = actual.map_err(|e| format!("{e:?}"));
            assert!(actual == reference, "{case}, arm {arm}");
            (direct, jump::hits())
        };
        let control = run(0);
        let trial = run(mode);
        if reference.is_ok() {
            assert!(
                control.0 && trial.0 && trial.1 > 0,
                "{case} {control:?} {trial:?}"
            );
        } else {
            assert!(!trial.0);
        }
        println!(
            "{case}\t{mode}\t{}\t{}\t{}\t{:?}",
            control.0,
            trial.0,
            trial.1,
            reference.as_ref().map(Vec::len)
        );
    }
}
