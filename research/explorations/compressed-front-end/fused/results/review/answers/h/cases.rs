use crate::gen::*;

pub struct Case {
    pub d: Vec<u8>,
    /// what it gives, if it is sound
    pub raw: Option<Vec<u8>>,
    /// the direct attempt is to take it
    pub direct: bool,
    pub what: String,
}

fn stream(rng: &mut Rng, o: &mut Bits, raw: &mut Vec<u8>, what: &mut String, levels: &[u8], wrong: &mut Option<Wrong>, real: &[Vec<u8>]) -> (bool, bool) {
    let level = usize::from(rng.pick(levels) - b'0');
    o.put(0x425a_6830 | level as u64, 32);
    let mut all = 0u32;
    let (mut sound, mut direct) = (true, true);
    let n = match rng.below(8) {
        0 => 0,
        1 => 1,
        2 => rng.range(4, 7),
        _ => rng.range(1, 4),
    };
    let same = rng.one_in(3).then(|| shape(rng, level * 100_000));
    let at = rng.below(n.max(1));
    for i in 0..n {
        let w = if i == at { wrong.take() } else { None }.unwrap_or_default();
        let b = block(rng, o, level, w, same, real);
        sound &= b.sound;
        direct &= !b.twice;
        all = all.rotate_left(1) ^ b.crc;
        raw.extend(&b.raw);
        *what += &format!("\n    {}", b.what);
    }
    o.put48(END);
    o.put(u64::from(all), 32);
    let pad = if rng.one_in(4) { rng.next() } else { 0 };
    o.close(pad);
    (sound, direct)
}

pub fn case(seed: u64, i: u64, kind: &str, levels: &[u8], real: &[Vec<u8>]) -> Case {
    let mut rng = Rng::new(seed.wrapping_mul(0x1000_0000_01b3) ^ i << 20);
    let rng = &mut rng;
    let kind = match kind {
        "any" => rng.pick(&["sound", "sound", "sound", "wrong", "wrong", "damaged"]),
        x => x,
    };
    let mut wrong = (kind == "wrong").then(|| match rng.below(19) {
        0 => Wrong::Magic,
        1 => Wrong::Crc,
        2 => Wrong::Random,
        3 | 4 => Wrong::Origin,
        5 => Wrong::OriginFar,
        6 | 7 => Wrong::TooLong(rng.pick(&[1, 1, 2, 3, 15, 16, 17, 40, 1000, 30_000])),
        8 => Wrong::NoBytes,
        9 => Wrong::Tables(rng.pick(&[0, 1, 7])),
        10 => Wrong::NoSelectors,
        11 | 12 => Wrong::Selector,
        13 => Wrong::LengthUsed,
        14 | 15 => Wrong::LengthUnused,
        16 => Wrong::FewSelectors,
        17 => Wrong::NoCode,
        _ => Wrong::LongRun,
    });
    let mut o = Bits::default();
    let (mut raw, mut what) = (Vec::new(), format!("{kind}"));
    let (mut sound, mut direct) = (true, true);
    let n = rng.pick(&[1, 1, 1, 2, 3]);
    for _ in 0..n {
        what += "\n  stream";
        let (s, x) = stream(rng, &mut o, &mut raw, &mut what, levels, &mut wrong, real);
        sound &= s;
        direct &= x;
    }
    let mut d = o.d;
    if kind == "damaged" {
        let bits = d.len() * 8;
        // often where a header is
        let starts = find(&d);
        for _ in 0..rng.pick(&[1, 1, 1, 2, 5]) {
            let at = match (rng.below(4), starts.is_empty()) {
                (0 | 1, false) => rng.pick(&starts) as usize + rng.below(3000),
                (2, false) => (rng.pick(&starts) as usize).saturating_sub(rng.below(300)),
                _ => rng.below(bits),
            }
            .min(bits - 1);
            match rng.below(8) {
                0 => {
                    d.truncate(at / 8);
                    what += &format!("\n  cut at {}", at / 8);
                }
                1 => {
                    let n = rng.range(1, 40);
                    d.extend((0..n).map(|_| if n % 2 == 0 { 0 } else { rng.next() as u8 }));
                    what += "\n  more behind";
                }
                2 => {
                    d.insert((at / 8).min(d.len()), rng.next() as u8);
                    what += "\n  a byte put in";
                }
                3 => {
                    let at = (at / 8).min(d.len().saturating_sub(6));
                    if d.len() > 6 {
                        d[at..at + 6].copy_from_slice(&MAGIC.to_be_bytes()[2..]);
                    }
                    what += "\n  a magic put in";
                }
                4 => {
                    if d.len() > 4 {
                        d[3] = rng.pick(b"0123456789:");
                    }
                    what += "\n  another level";
                }
                _ => {
                    if let Some(x) = d.get_mut(at / 8) {
                        *x ^= 1 << (at % 8);
                    }
                    what += &format!("\n  a bit at {at}");
                }
            }
            if d.is_empty() {
                break;
            }
        }
        sound = false;
    }
    Case { d, raw: sound.then_some(raw), direct, what }
}

pub fn find(d: &[u8]) -> Vec<u64> {
    let mut v = 0u64;
    let mut out = Vec::new();
    for (i, &x) in d.iter().enumerate() {
        v = v << 8 | u64::from(x);
        for s in (0..8).rev() {
            if i >= 6 && v >> s & 0xffff_ffff_ffff == MAGIC {
                out.push(i as u64 * 8 + 8 - s - 48);
            }
        }
    }
    out
}

