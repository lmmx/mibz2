// Compare the public range contract with the pinned Parallel model.
use mibz2::{decode_blocks, ErrorKind, Kernels};
use std::io::{self, Read};

fn main() {
    let mut data = Vec::new();
    io::stdin().read_to_end(&mut data).unwrap();
    let k = Kernels::detect();
    let mut out = vec![0xcc];
    let case = std::env::args().nth(1).unwrap();
    let (start, end, level) = match case.as_str() {
        "empty-input" => (0, 1, 1),
        "late" => (32, 384, 1),
        "second" => (208, 384, 1),
        "short" => (32, 207, 1),
        "footer" => (208, 209, 1),
        "level-1" => (32, 208, 1),
        "level-2" => (32, 208, 2),
        _ => unreachable!(),
    };
    match decode_blocks(&data, start, end, level, k, &mut out) {
        Err(e) => {
            let index = u64::from(case == "late");
            assert_eq!(e.block, Some(index));
            assert_eq!(e.bit, Some(if index == 1 { 208 } else { start }));
            match case.as_str() {
                "empty-input" => assert_eq!(e.kind, ErrorKind::Truncated),
                "short" => assert_eq!(e.kind, ErrorKind::RangeOvershoot),
                "late" | "second" => assert!(matches!(e.kind, ErrorKind::BlockCrc { .. })),
                _ => panic!("unexpected {e:?}"),
            }
            assert_eq!(
                out,
                if index == 1 {
                    vec![0xcc, 65]
                } else {
                    vec![0xcc]
                }
            );
            println!("{case} {:?} {:?} {:?} {out:02x?}", e.kind, e.block, e.bit);
        }
        Ok(r) => {
            if case == "footer" {
                assert!(r.stream_end && r.blocks.is_empty());
                assert_eq!(r.end, 288);
                assert_eq!(out, [0xcc]);
            } else {
                assert!(case == "level-1" || case == "level-2");
                assert_eq!(out, [0xcc, 65]);
                assert_eq!(r.blocks, [(32, 208, 0x81b02d8b)]);
                assert_eq!(r.end, 208);
                assert!(!r.stream_end);
            }
            println!("{case} {} {} {out:02x?}", r.end, r.stream_end);
        }
    }
}
