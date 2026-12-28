//! What a worker holds, and the most that it has ever held, over blocks of any level, size and kind
//! in any order, against what the shipped decoder held after the same blocks (`SHIPPED`).
//!
//! No input may make a worker's memory larger than that by more than a few kB. What would: a buffer
//! that doubles where it was filled to the row before, a second buffer beside one that a later step
//! has, room for what a header says rather than for what the block holds.
use super::*;
use crate::closed_pages::{counted, Rnd};
use crate::made_blocks;

/// A block: its file, what it decodes to, its level; and whether it is refused: for more rows than
/// its level allows, or (by chance) a run without its count at the end
pub(super) struct Made {
    pub(super) file: Vec<u8>,
    pub(super) raw: Vec<u8>,
    pub(super) level: u32,
    pub(super) refused: bool,
}

const BLOCKS: usize = 6;

/// One block of any kind that the decoder has a way of its own for
pub(super) fn made(g: &mut Rnd) -> Made {
    let level = 1 + g.below(9) as u32;
    let most = level as usize * 100_000;
    let kind = g.below(9);
    let rows = match (kind, g.below(4)) {
        (8, _) => 1 + g.below(300),
        // refused at its very end
        (_, 0) if kind < 3 => most + 1 + g.below(40),
        (_, 0 | 1) => most,
        (_, 2) => 1 + g.below(most),
        _ => 1 + g.below(most / 10),
    };
    let bytes = match kind {
        1 | 5 => 256,
        _ => g.one_of(&[2, 40, 90, 190, 200, 255]),
    };
    let (mut runs, mut n, mut last): (Vec<(u8, u32)>, _, _) = (Vec::new(), 0, 0);
    while n < rows {
        let w = match kind {
            // text and binaries: about a record for two rows, as the windows' front and the walk
            // take it
            0 | 1 => g.one_of(&[1, 1, 1, 2, 3]) + if g.below(60) == 0 { g.below(300) } else { 0 },
            // what is put to the open kernel, and refused, below 0.15 records a row and above
            2 => g.one_of(&[1, 1, 1, 1, 1, 40]),
            3 => g.one_of(&[1, 2, 2, 2, 2, 24]),
            // and what it takes: outright, and by its count
            4 if g.below(3) == 0 => 1 + g.below(4),
            4 => 10 + g.below(30),
            // noise: the column's way
            5 => 1 + usize::from(g.below(40) == 0),
            // hardly any record
            6 => 1 + g.below(400),
            7 => g.one_of(&[1, 2, 3, 60]),
            _ => 1 + g.below(9),
        };
        last = (last + 1 + g.below(bytes - 1)) % bytes;
        runs.push((last as u8, w.min(rows - n) as u32));
        n += w;
    }
    let (file, raw) = made_blocks::file(level, &runs, g.below(rows) as u32);
    let refused = match crate::decode(&file) {
        Ok(out) => {
            assert!(out == raw && rows <= most);
            false
        }
        Err(_) => true,
    };
    Made {
        file,
        raw,
        level,
        refused,
    }
}

/// One worker over the blocks: bytes held after each, and the most until then
fn worker(blocks: &[Made], k: Kernels, what: &str) -> [(u32, u32); BLOCKS] {
    let (mut decoder, mut buf) = (Decoder::default(), Buffer::default());
    let pool = Pool::new(State::fresh(0), 1);
    let (mut held, mut peak) = (0, 0);
    let mut after = [(0, 0); BLOCKS];
    for (i, b) in blocks.iter().enumerate() {
        let (plan, more, most) =
            counted(|| decoder.plan(&pool, 0, &b.file, 32, b.level, &mut buf, k));
        peak = peak.max(held + most);
        held += more;
        assert_eq!(plan.is_none(), b.refused, "{what}, block {i}");
        if let Some(plan) = plan {
            let mut out = vec![0; plan.len];
            assert_eq!(buf.finish(&mut out, k), Some(plan.crc), "{what}, block {i}");
            assert!(out == b.raw, "{what}, block {i}");
        }
        after[i] = (held as u32, peak as u32);
    }
    after
}

/// The kernels, where the windows' front and the open kernel are taken
pub(super) fn on() -> Option<Kernels> {
    let k = Kernels::detect();
    let on = k.avx2
        && std::is_x86_feature_detected!("bmi2")
        && std::is_x86_feature_detected!("lzcnt")
        && std::is_x86_feature_detected!("popcnt");
    on.then_some(k)
}

/// The bytes that may be held over `SHIPPED`
const OVER: u32 = 1_000;

#[test]
fn a_worker_holds_what_the_shipped_one_held() {
    let Some(k) = on() else { return };
    let mut g = Rnd(0x9e37_79b9_7f4a_7c15);
    for (order, shipped) in SHIPPED.iter().enumerate() {
        let mut blocks: Vec<Made> = (0..BLOCKS).map(|_| made(&mut g)).collect();
        match order {
            0..=3 => blocks.sort_by_key(|b| b.level),
            4..=7 => blocks.sort_by_key(|b| std::cmp::Reverse(b.level)),
            8..=11 => blocks.sort_by_key(|b| b.raw.len()),
            _ => {}
        }
        let after = worker(&blocks, k, &format!("order {order}"));
        println!("    {after:?},");
        for (i, (now, then)) in after.iter().zip(shipped).enumerate() {
            let what = format!("order {order}, block {i}: {now:?}, and shipped {then:?}");
            assert!(now.0 <= then.0 + OVER && now.1 <= then.1 + OVER, "{what}");
        }
    }
}

/// The shipped decoder's (held, most) after each block of each order
const SHIPPED: [[(u32, u32); BLOCKS]; 28] = [
    [
        (83922, 984022),
        (1129174, 1129174),
        (1129174, 1129174),
        (481560, 1383708),
        (5119426, 5120450),
        (8467960, 8468984),
    ],
    [
        (81674, 981774),
        (2816522, 2816538),
        (5536055, 5537079),
        (10145058, 10145058),
        (10560970, 10560970),
        (10656299, 10656331),
    ],
    [
        (3256594, 3256594),
        (3519122, 3519186),
        (6644004, 6645028),
        (10087408, 10087408),
        (14090872, 14090872),
        (18372182, 18373206),
    ],
    [
        (2345690, 2345706),
        (3924808, 3925576),
        (5604435, 5605459),
        (5866835, 5866899),
        (5866835, 5866899),
        (7462917, 7462927),
    ],
    [
        (7563422, 7564446),
        (8575028, 8576020),
        (8698172, 8699196),
        (8707988, 8707988),
        (11485004, 11485004),
        (11616076, 11616076),
    ],
    [
        (564258, 1464358),
        (6376686, 6376686),
        (7077710, 7077710),
        (10183412, 10183412),
        (13229512, 13230536),
        (13243376, 13244400),
    ],
    [
        (4632866, 4632866),
        (5157666, 5157730),
        (5201102, 5201102),
        (9569828, 9569828),
        (12757480, 12758504),
        (12757588, 12758504),
    ],
    [
        (5300833, 5300833),
        (11743507, 11743507),
        (16195245, 16196269),
        (15295145, 16196269),
        (15295145, 16197293),
        (16195245, 16197293),
    ],
    [
        (902100, 902100),
        (1062978, 1062978),
        (1388539, 1388539),
        (2783169, 2784193),
        (4404217, 4404233),
        (3613643, 4515791),
    ],
    [
        (935733, 935733),
        (1274144, 1274144),
        (2855393, 2855408),
        (2863361, 3763461),
        (7164657, 7164657),
        (7498305, 7498305),
    ],
    [
        (909777, 909777),
        (997011, 997011),
        (1552109, 1553133),
        (3283925, 3284949),
        (5779398, 5780422),
        (9667668, 9668692),
    ],
    [
        (909297, 909297),
        (1697966, 1698030),
        (1828730, 1828730),
        (2548194, 2548230),
        (3430548, 3430548),
        (3430548, 3430612),
    ],
    [
        (3861600, 3861600),
        (3861600, 3861600),
        (5882962, 5882962),
        (5882962, 5882962),
        (6145106, 6145170),
        (6145106, 6145170),
    ],
    [
        (9709217, 9709217),
        (9709297, 9709297),
        (13300389, 13300645),
        (17330889, 17331913),
        (17330889, 17331913),
        (17873383, 17874407),
    ],
    [
        (3675065, 3676089),
        (3842320, 3843344),
        (3842384, 3843344),
        (3842384, 3843408),
        (6977056, 6978080),
        (6344772, 7253064),
    ],
    [
        (1516954, 1517018),
        (3860932, 3860932),
        (3521144, 4425340),
        (9765400, 9765400),
        (10444051, 10445075),
        (10449003, 10449003),
    ],
    [
        (5898908, 5899932),
        (6002473, 6003433),
        (6850265, 6850313),
        (7299376, 7300400),
        (7354737, 7355761),
        (7354929, 7355761),
    ],
    [
        (3840223, 3840223),
        (7246365, 7247389),
        (7891197, 7891261),
        (7019563, 7936047),
        (7919663, 7936047),
        (10219789, 10219789),
    ],
    [
        (914042, 914042),
        (10618848, 10618848),
        (10863856, 10864880),
        (11064880, 11064880),
        (18190880, 18190880),
        (18190880, 18190880),
    ],
    [
        (3705352, 3705352),
        (4055200, 4055248),
        (8220352, 8221376),
        (8764023, 8765047),
        (10363205, 10364229),
        (10363205, 10364229),
    ],
    [
        (4628879, 4629903),
        (8219350, 8220374),
        (9613102, 9613998),
        (9971446, 9971446),
        (9054962, 9971446),
        (9955062, 9971446),
    ],
    [
        (9439790, 9439790),
        (9447966, 9447966),
        (9697090, 9697090),
        (9697090, 9697090),
        (9814802, 9814850),
        (12854858, 12854858),
    ],
    [
        (3403428, 3404452),
        (3403428, 3404452),
        (12198290, 12198290),
        (11296142, 12198290),
        (12196242, 12198290),
        (12196242, 12198290),
    ],
    [
        (1019750, 1019750),
        (8487646, 8487646),
        (12912178, 12913202),
        (12912178, 12913202),
        (13213148, 13214172),
        (13227138, 13228162),
    ],
    [
        (2921135, 2921135),
        (2646961, 3551157),
        (7992117, 7992117),
        (7092017, 7992117),
        (7993173, 7993173),
        (8840144, 8841168),
    ],
    [
        (901875, 901875),
        (909834, 909834),
        (918048, 918048),
        (3729660, 3729660),
        (3488430, 4392626),
        (4466182, 4466182),
    ],
    [
        (5963236, 5964004),
        (6023667, 6024435),
        (7298381, 7298403),
        (7298381, 7298403),
        (7998445, 7998445),
        (8018608, 8019632),
    ],
    [
        (1916728, 1916728),
        (3369944, 3369944),
        (7157022, 7157022),
        (9396382, 9396382),
        (9818702, 9818766),
        (9818702, 9818766),
    ],
];
