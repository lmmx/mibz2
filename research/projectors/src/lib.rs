//! CFAR-style projectors over recorded memory-access logs (`dstl 1`, FORMAT.md). Each answers
//! one question about any log and knows nothing about the code that produced it.
pub mod asm;
pub mod cache;
pub mod calibrate;
pub mod compute;
pub mod core_model;
pub mod footprint;
pub mod hazard;
pub mod latency;
pub mod log;

#[cfg(test)]
mod tests {
    use crate::cache::{self, Machine};
    use crate::compute::{self, ComputeOpts};
    use crate::latency;
    use crate::log::{Log, Rec, Region, NONE};

    fn sample_log() -> Log {
        Log {
            meta: vec![("instructions".into(), "s0 4000 s1 8000".into())],
            regions: vec![
                Region { id: 0, name: "a".into(), base: 0x1000_0000, bytes: 1 << 20 },
                Region { id: 1, name: "b".into(), base: 0x2000_0000, bytes: 1 << 20 },
            ],
            stages: vec!["s0".into(), "s1".into()],
            recs: vec![
                Rec { addr: 0x1000_0000, dep: NONE, size: 4, kind: 0, stage: 0 },
                Rec { addr: 0x1000_0400, dep: 0, size: 4, kind: 0, stage: 0 },
                Rec { addr: 0x2000_0000, dep: 1, size: 16, kind: 1, stage: 1 },
                Rec { addr: 0x2002_0000, dep: NONE, size: 16, kind: 1, stage: 1 },
                Rec { addr: 0x2002_0000, dep: NONE, size: 16, kind: 0, stage: 1 },
            ],
        }
    }

    #[test]
    fn generic_log_transforms() {
        let l = sample_log();
        let ds = l.drop_stage("s0");
        assert_eq!(ds.recs.len(), 3);
        assert_eq!(ds.recs[0].dep, NONE);

        let dr = l.drop_region("b");
        assert_eq!(dr.recs.len(), 2);
        assert_eq!(dr.recs[1].dep, 0);

        let rg = l.ring_region(Some("s1"), "b", 4096);
        assert_eq!(rg.recs[3].addr, 0x2000_0000);

        let ts = l.thin_stores("s1", 1, 2);
        assert_eq!(ts.recs.len(), 4);

        let tt = l.thin_stage("s0", 1, 2);
        assert_eq!(tt.recs.len(), 4);

        let bn = l.bin_stage("s0", 2);
        assert_eq!(bn.recs.len(), 5);
        assert!(bn.recs[0].addr <= bn.recs[1].addr);
    }

    #[test]
    fn generic_cache_options() {
        let l = sample_log();
        let m = Machine::i9_10900k();
        let mut o = cache::Options::default();
        o.bypass_store_regions = vec!["b".into()];
        let r = cache::run(&m, &[&l], &o);
        assert!(r.nt_stores >= 2);

        let mut o2 = cache::Options::default();
        o2.cores = 2;
        o2.stagger = true;
        o2.partition_l3 = true;
        o2.shared_regions = vec!["a".into()];
        o2.rotate_region = Some(("b".into(), 2));
        o2.passes = 2;
        let r2 = cache::run(&m, &[&l, &l], &o2);
        assert_eq!(r2.levels.len(), 2);

        let mut o3 = cache::Options::default();
        o3.cores = 2;
        o3.smt = 2;
        o3.interleave_quantum = 2;
        let r3 = cache::run(&m, &[&l, &l], &o3);
        assert_eq!(r3.levels.len(), 2);
    }

    #[test]
    fn generic_compute_projector() {
        let l = sample_log();
        let m = Machine::i9_10900k();
        let r = cache::run(&m, &[&l], &cache::Options::default());
        let p = latency::Params::of(&m);
        let lat = latency::project(&m, p, &l, &r.levels[0]);
        let mut co = ComputeOpts::default();
        let c0 = compute::project(&m, p, &l, &lat, &co);
        assert_eq!(c0.total_insns, 12_000);
        co.scale_insns.push(("s1".into(), 1, 2));
        let c1 = compute::project(&m, p, &l, &lat, &co);
        assert_eq!(c1.total_insns, 8_000);
        assert!(c1.t_issue_us < c0.t_issue_us);
    }
}
