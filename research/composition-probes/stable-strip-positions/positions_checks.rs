// Direct tests of resource exhaustion, including cycles with no terminal.
#[cfg(test)]
mod rank_prefix_tests_limits {
    use super::*;

    fn run(x: u32, w: u32, m: u32, test: impl FnOnce(Project<'_>)) {
        let mut hits = Vec::new();
        let n = m + w;
        // ONE_IMAGE
        let p = Project {
            images,
            hits: &mut hits,
            queries: 0,
            rows: 0,
        };
        test(p);
    }

    #[test]
    fn depth_and_fragment_limits() {
        // Y maps back to itself indefinitely.
        run(0, 200, 5, |mut p| {
            assert_eq!(p.inverse(0, 200, 0, 0), None);
            assert_eq!(p.queries, 1024);
            assert!(p.hits.is_empty());
        });
        // At every step one trailing row has to be parked for later.
        run(1, 200, 1, |mut p| {
            assert_eq!(p.inverse(0, 201, 0, 0), None);
            assert_eq!(p.queries, 17);
            assert!(p.hits.is_empty());
        });
        run(1, 1, 2, |mut p| {
            assert_eq!(p.inverse(0, 1, 0, 0), Some(()));
            assert_eq!(p.queries, 2);
            assert_eq!(
                p.hits.as_slice(),
                &[Hit {
                    row: 0,
                    j: 65539,
                    letter: 0
                }]
            );
            // The same thick position is a negative if checking only I.
            assert_eq!(p.inverse(0, 1, 0, 2), Some(()));
            assert_eq!(p.hits.len(), 1);
        });
    }

    #[test]
    fn offsets_and_packets() {
        run(0, 1, 8000, |mut p| {
            assert_eq!(p.record(2, 13, 1, 8), Some(()));
            assert_eq!(p.record(15, 1, 1, 9), Some(()));
            assert_eq!(p.record(2, 10, 1, 3), Some(()));
            assert_eq!(p.record(2, 10, 1, 4), None);
            assert_eq!(p.record(13, 2, 1, 12), None);
            assert_eq!(p.record(0, 16, 1, 0), Some(()));
            assert_eq!(p.hits.len(), 4);
        });
        run(0, 1, 8000, |mut p| {
            assert_eq!(p.inverse(1, 4095, 1, 2), Some(()));
            assert_eq!(p.inverse(4096, 1, 1, 2), None);
            assert_eq!((p.hits.len(), p.rows), (1, 4095));
        });
        run(0, 1, 8000, |mut p| {
            for i in 0..128 {
                assert_eq!(p.record(i, 1, 2, 1), Some(()));
            }
            assert_eq!(p.record(128, 1, 2, 1), None);
            assert_eq!((p.hits.len(), p.rows), (128, 128));
        });
        let mut meta = RleMeta::default();
        meta.positioned = true;
        meta.hits.push(Hit::default());
        meta.reset();
        assert!(!meta.positioned && meta.hits.is_empty());
    }
}
