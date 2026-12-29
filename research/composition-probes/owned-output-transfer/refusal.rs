// Attached only to a disposable budget.rs test tree by refusal.sh.
#[forbid(unsafe_code)]
mod injected {
    use super::*;
    use std::{cell::RefCell, env, fs, path::PathBuf};

    std::thread_local! {
        // Fail first N and optionally every speculative replacement after that.
        static LOG: RefCell<(usize, bool, Vec<usize>)> = const { RefCell::new((0, false, Vec::new())) };
    }

    fn reset(fail: usize, replacements: bool) {
        LOG.with(|v| *v.borrow_mut() = (fail, replacements, Vec::new()));
    }

    fn history() -> Vec<usize> {
        LOG.with(|v| v.borrow().2.clone())
    }

    pub(super) fn request(n: usize) -> Option<Vec<u8>> {
        let reject = LOG.with(|v| {
            let mut l = v.borrow_mut();
            l.2.push(n);
            l.2.len() <= l.0 || (l.1 && l.2.len() > l.0 + 1)
        });
        if reject {
            return None;
        }
        crate::demand_zero::try_zeroed(n)
    }

    fn malformed(data: &[u8], n: &str) {
        for variant in ["first_crc", "final_crc", "extra_candidate"] {
            let mut bad = data.to_vec();
            let end = bad.len();
            match variant {
                "first_crc" => bad[10] ^= 0x40,
                "final_crc" => bad[end - 3] ^= 1,
                _ => bad.extend_from_slice(b"BZh91AY&SY"),
            }
            // Prove the speculative path actually ran on malformed input.
            let bits = candidates(&bad, 4).unwrap();
            let model = Decode::new(&bad, &bits, 1).unwrap();
            let b = budget(&bad, &bits, &model.levels, 4).unwrap();
            assert!(b.capacity < b.suggested && b.suggested <= MAX_OUTPUT);
            let serial = crate::decode_parallel(&bad, 1).unwrap_err();
            for failures in [0, 1] {
                reset(failures, false);
                assert!(attempt_budget(&bad, 4, MAX_OUTPUT).is_none());
                let calls = history();
                assert_eq!(calls[0], b.suggested);
                if failures == 1 {
                    assert_eq!(calls[1], b.capacity);
                }
                reset(failures, false);
                assert_eq!(crate::decode_parallel(&bad, 4).unwrap_err(), serial);
            }
            println!("{n} {variant} first_request={} {serial:?}", b.suggested);
        }
    }

    #[test]
    fn transfer_refusal() {
        let root = PathBuf::from(env::var_os("TRANSFER_FIXTURES").unwrap());
        for name in ["events", "alerts", "trail", "decoy"] {
            let data = fs::read(root.join(format!("{name}.bz2"))).unwrap();
            let want = fs::read(root.join(format!("{name}.raw"))).unwrap();
            let bits = candidates(&data, 4).unwrap();
            let model = Decode::new(&data, &bits, 1).unwrap();
            let b = budget(&data, &bits, &model.levels, 4).unwrap();
            assert!(b.capacity < b.suggested && b.suggested <= MAX_OUTPUT);
            // All optional requests refused. Must try the old request,
            // and keep growing if fresh prefix-preserving storage is refused.
            for deny_growth in [false, true] {
                reset(1, deny_growth);
                let (out, w) = attempt_budget(&data, 4, MAX_OUTPUT).unwrap();
                assert!(out == want && w == b.workers);
                let calls = history();
                assert!(calls.starts_with(&[b.suggested, b.capacity]));
                if name == "trail" {
                    assert!(calls.len() > 2, "missing late growth");
                }
                println!("{name} fail_first deny_replacements={deny_growth} requests {calls:?}");
            }
            // A caller permitting only the old reservation sees no extra request.
            reset(0, false);
            let (out, _) = attempt_budget(&data, 4, b.capacity).unwrap();
            assert!(out == want);
            drop(out);
            assert_eq!(history()[0], b.capacity);
            // Both initial reservations fail. The entire attempt must refuse.
            reset(2, false);
            assert!(attempt_budget(&data, 4, MAX_OUTPUT).is_none());
            assert_eq!(history(), [b.suggested, b.capacity]);
            malformed(&data, name);
        }
        // An actual, bounded output must never turn the prediction into permission.
        let data = fs::read(root.join("events.bz2")).unwrap();
        let want = fs::read(root.join("events.raw")).unwrap();
        reset(0, false);
        assert!(attempt_within(&data, 4, MAX_OUTPUT, want.len() - 1).is_none());
        reset(0, false);
        let (out, _) = attempt_within(&data, 4, MAX_OUTPUT, want.len()).unwrap();
        assert!(out == want);

        // Grow before and after wrap. The nominal estimate covers the
        // small members, then the long run at ticket 87 exceeds it.
        use std::io::Write;
        let mut data = Vec::new();
        let mut want = Vec::new();
        for i in 0..125 {
            let n = if i == 87 {
                2_300_000
            } else {
                [1, 191, 192, 193][i % 4]
            };
            let mut enc = bzip2::write::BzEncoder::new(Vec::new(), bzip2::Compression::best());
            let chunk = vec![i as u8; n];
            enc.write_all(&chunk).unwrap();
            data.extend(enc.finish().unwrap());
            want.extend(chunk);
        }
        for n in [1, 2, 4, 10] {
            reset(0, true);
            let (out, _) = attempt_within(&data, n, 1, want.len()).unwrap();
            let calls = history();
            assert!(out == want && calls[0] == 1 && calls.len() >= 3);
            println!("wrap {n} workers deny_replacements=true requests {calls:?}");
        }
    }
}
