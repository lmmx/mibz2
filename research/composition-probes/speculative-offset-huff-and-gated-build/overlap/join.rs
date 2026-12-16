// Included ahead of Huff in the private 0.5.31 build. For each fixed
// 8-bit suffix, pack all possible actions after an ordinary short root.
// Fields 0:10,11:21,22:32,33:43 are (advance,extra,symbol) for d=7..10.
// The top 20 bits contain identities for d=1..6. Three of these overlap:
// 4 >> 1 == 2, 4 >> 2 == 1 and 6 >> 1 == 3. A shift of 60 zero-fills
// the missing upper bits of the last field. Only bits 0..=6 of an
// identity matter, as the extra byte is then outside the stored length.
const IDENTITIES: u64 = (4 << 44) | (6 << 52) | (5 << 60);
const SELECT: [u32; 16] = [0, 46, 45, 53, 44, 60, 52, 0, 11, 22, 33, 0, 0, 0, 0, 0];
// The selector codes are disjoint from 1..=10. A single tail table
// recovers both the original and the recoded advance.
const ADVANCE: [u8; 64] = {
    let mut a = [0; 64];
    let mut d = 1;
    while d <= 10 {
        assert!(a[d] == 0 && a[SELECT[d] as usize] == 0);
        a[d] = d as u8;
        a[SELECT[d] as usize] = d as u8;
        d += 1;
    }
    a
};

impl Huff {
    fn prepare_suffix(&mut self, triples: bool) {
        self.extend = triples && self.multi;
        if !self.extend {
            return;
        }
        // A padded prefix names its FIRST ordinary symbol only if that
        // symbol ends in the known prefix. All its completions then agree.
        let mut actions = [0u16; 256];
        for (i, a) in actions.iter_mut().enumerate() {
            let e = self.lut[i << 2];
            let s = (e >> SYM1) & 255;
            let len = u16::from(self.sym_len[s as usize]);
            if e >> CNT_SH != 0 && s < 16 && len <= 8 {
                *a = len | 64 | ((s as u16) << 7);
            }
        }
        for (x, out) in self.suffix.iter_mut().enumerate() {
            let field = |j: usize| -> u64 {
                let a = actions[(x << j) & 255];
                7 + j as u64
                    + if (a & 15) <= 8 - j as u16 {
                        a as u64
                    } else {
                        0
                    }
            };
            *out = IDENTITIES | field(0) | (field(1) << 11) | (field(2) << 22) | (field(3) << 33);
        }
        for e in &mut self.lut {
            if *e >> CNT_SH != 0 {
                *e = (*e & !63) | SELECT[(*e & 15) as usize];
            }
        }
    }
}

macro_rules! joint {
    ($h:expr, $r:ident, $ck:ident, $batch:ident, $bk:ident) => {{
        debug_assert!($r.live >= 15);
        let e = $h.lut[$r.peek_live(LUT_BITS) as usize];
        let offsets = $h.suffix[(($r.buf >> 49) & 255) as usize];
        let c = (e >> CNT_SH) as usize;
        if c != 0 {
            let action = offsets.wrapping_shr(e) as u32;
            debug_assert!((1..=15).contains(&(action & 63)));
            $r.buf = $r.buf.wrapping_shl(action);
            $r.live -= action & 15;
            let i = $bk & 15;
            $batch[i..i + 4].copy_from_slice(&(e >> SYM1).to_le_bytes());
            $batch[i + c] = ((action >> 7) & 15) as u8;
            $bk += c + ((action >> 6) & 1) as usize;
        } else {
            cold();
            slow!(e, $ck + $bk, $batch[$bk & 15]);
            $bk += 1;
        }
    }};
}
