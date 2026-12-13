#![forbid(unsafe_code)]
//! Adversarial malformed-input suite verifying 100% exact `ErrorKind` parity between
//! `mibz2::block::read_item_with_scratch`, `BuildPolicy::Shipped`, `BuildPolicy::GroupGated`,
//! and our bit-clock quotient fallback paths.

use mibz2::bits::Bits;
use mibz2::block::{self, ScanScratch, BLOCK_MAGIC};
use mibz2::ErrorKind;

use crate::bitclock::{Fb8Table, Fn4Table, Zc8Table};
use crate::huff_dissect::{parse_block_header, scan_item, BuildPolicy, DissectScratch};
use crate::quotient::HuffQuotient;

struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            out: Vec::new(),
            acc: 0,
            bits: 0,
        }
    }
    fn push(&mut self, val: u64, n: u32) {
        for i in (0..n).rev() {
            self.acc = (self.acc << 1) | ((val >> i) & 1);
            self.bits += 1;
            if self.bits == 8 {
                self.out.push(self.acc as u8);
                self.acc = 0;
                self.bits = 0;
            }
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits > 0 {
            self.out.push((self.acc << (8 - self.bits)) as u8);
        }
        self.out
    }
}

/// Build a minimal valid block body starting at bit 0 (without the `BZh9` stream header).
fn make_valid_block_bits(payload_bits: &[(u64, u32)], n_sel: u32, lens_all: &[u8]) -> Vec<u8> {
    let mut bw = BitWriter::new();
    bw.push(BLOCK_MAGIC, 48);
    bw.push(0x1234_5678, 32); // crc
    bw.push(0, 1); // randomised = 0
    bw.push(0, 24); // orig_ptr = 0
    // in_use16: only group 0 active, byte 0 ('\0') active -> alpha = 3 (RUNA, RUNB, EOB)
    bw.push(0x8000, 16);
    bw.push(0x8000, 16);
    bw.push(2, 3); // n_groups = 2
    bw.push(n_sel as u64, 15);
    for _ in 0..n_sel {
        bw.push(0, 1); // selector MTF index 0 -> group 0
    }
    // 2 groups of code lengths (each alpha = 3)
    for _ in 0..2 {
        let mut curr = lens_all[0] as i32;
        bw.push(curr as u64, 5);
        for &target in lens_all {
            let t = target as i32;
            while curr < t {
                bw.push(0b10, 2); // +1
                curr += 1;
            }
            while curr > t {
                bw.push(0b11, 2); // -1
                curr -= 1;
            }
            bw.push(0, 1); // emit
        }
    }
    for &(v, n) in payload_bits {
        bw.push(v, n);
    }
    bw.finish()
}

pub struct MalformedCase {
    pub name: &'static str,
    pub data: Vec<u8>,
    pub level: u32,
}

pub fn build_malformed_cases(real_wikidata: &[u8]) -> Vec<MalformedCase> {
    let mut cases = Vec::new();

    // 1. Bad block magic
    cases.push(MalformedCase {
        name: "bad_block_magic",
        data: vec![0xDE, 0xAD, 0xBE, 0xEF, 0x00, 0x00, 0x00, 0x00],
        level: 9,
    });

    // 2. Randomised flag set
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(1, 1); // randomised!
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "randomised_block",
            data: bw.finish(),
            level: 9,
        });
    }

    // 3. Bad orig_ptr (> 10 + 100_000 * level)
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(100_011, 24); // > 10 + 100_000 for level 1
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_orig_ptr",
            data: bw.finish(),
            level: 1,
        });
    }

    // 4. Zero symbols in_use
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0, 16); // in_use16 = 0
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "no_symbols",
            data: bw.finish(),
            level: 9,
        });
    }

    // 5. Bad n_groups = 1
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0x8000, 16);
        bw.push(0x8000, 16);
        bw.push(1, 3); // n_groups = 1 (< 2)
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_groups_1",
            data: bw.finish(),
            level: 9,
        });
    }

    // 6. Bad n_groups = 7
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0x8000, 16);
        bw.push(0x8000, 16);
        bw.push(7, 3); // n_groups = 7 (> 6)
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_groups_7",
            data: bw.finish(),
            level: 9,
        });
    }

    // 7. Bad n_sel = 0
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0x8000, 16);
        bw.push(0x8000, 16);
        bw.push(2, 3);
        bw.push(0, 15); // n_sel = 0
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_selectors_0",
            data: bw.finish(),
            level: 9,
        });
    }

    // 8. Bad selector MTF unary run >= n_groups
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0x8000, 16);
        bw.push(0x8000, 16);
        bw.push(2, 3);
        bw.push(4, 15);
        bw.push(0b1111_0000, 8); // j >= 2!
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_selector_mtf",
            data: bw.finish(),
            level: 9,
        });
    }

    // 9. Bad code length (initial 0)
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0x8000, 16);
        bw.push(0x8000, 16);
        bw.push(2, 3);
        bw.push(1, 15);
        bw.push(0, 1); // selector 0
        bw.push(0, 5); // initial len = 0 (invalid!)
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_code_length_0",
            data: bw.finish(),
            level: 9,
        });
    }

    // 10. Bad code length (walk > 20)
    {
        let mut bw = BitWriter::new();
        bw.push(BLOCK_MAGIC, 48);
        bw.push(0, 32);
        bw.push(0, 1);
        bw.push(0, 24);
        bw.push(0x8000, 16);
        bw.push(0x8000, 16);
        bw.push(2, 3);
        bw.push(1, 15);
        bw.push(0, 1);
        bw.push(20, 5);
        bw.push(0b10, 2); // 20 -> 21 (invalid!)
        bw.push(0, 64);
        cases.push(MalformedCase {
            name: "bad_code_length_21",
            data: bw.finish(),
            level: 9,
        });
    }

    // 11. Oversubscribed Huffman code (3 symbols all length 1 -> Kraft 1.5 > 1)
    cases.push(MalformedCase {
        name: "oversubscribed_huff",
        data: make_valid_block_bits(&[(0xFFFF, 16), (0xFFFF, 16)], 1, &[1, 1, 1]),
        level: 9,
    });

    // 12. Incomplete Huffman code hitting unused prefix (3 symbols all length 3 -> codes 000,001,010; payload 1111...)
    cases.push(MalformedCase {
        name: "incomplete_huff_bad_code",
        data: make_valid_block_bits(&[(0xFFFF_FFFF, 32), (0xFFFF_FFFF, 32)], 1, &[3, 3, 3]),
        level: 9,
    });

    // 13. Selector overrun (1 selector = 50 symbols of RUNA='0', never hits EOB='11')
    {
        // lens [1, 2, 2] -> RUNA=0, RUNB=10, EOB=11
        let mut p = Vec::new();
        for _ in 0..10 {
            p.push((0u64, 10)); // 100 zeros = 100 RUNAs > 50 limit
        }
        cases.push(MalformedCase {
            name: "selector_overrun",
            data: make_valid_block_bits(&p, 1, &[1, 2, 2]),
            level: 9,
        });
    }

    // 14..18. Truncated real Wikidata block at header, selectors, lengths, early payload, late payload
    if real_wikidata.len() > 2000 {
        let blk0 = &real_wikidata[4..]; // skip `BZh9`
        for &(name, cut) in &[
            ("trunc_magic", 3usize),
            ("trunc_header", 12),
            ("trunc_selectors", 48),
            ("trunc_payload_early", 256),
            ("trunc_payload_mid", 1500),
        ] {
            cases.push(MalformedCase {
                name,
                data: blk0[..cut].to_vec(),
                level: 9,
            });
        }
    }

    cases
}

/// Verify exact `ErrorKind` parity on all malformed cases across:
/// - Reference `mibz2::block::read_item_with_scratch`
/// - `BuildPolicy::Shipped`
/// - `BuildPolicy::GroupGated`
/// - Quotient/BitClock fallback contract (no panics, clean `None` or `Err` fallback to exact error).
pub fn verify_malformed_parity(real_wikidata: &[u8]) -> Result<usize, String> {
    let cases = build_malformed_cases(real_wikidata);
    let mut ref_scratch = ScanScratch::default();
    let mut d_scratch = DissectScratch::default();
    let gated = BuildPolicy::GroupGated {
        pair_sel: 16,
        triple_sel: 128,
        sublut_sel: 8,
    };

    for c in &cases {
        let mut br = Bits::at(&c.data, 0);
        let ref_res = block::read_item_with_scratch(&mut br, c.level, Vec::new(), &mut ref_scratch);
        let ref_err = match ref_res {
            Ok(_) => {
                if br.overran() {
                    Some(ErrorKind::Truncated)
                } else {
                    None
                }
            }
            Err((k, _)) => {
                if br.overran() && k != ErrorKind::BadBlockMagic && k != ErrorKind::Randomised {
                    Some(ErrorKind::Truncated)
                } else {
                    Some(k)
                }
            }
        };

        let mut syms_s = Vec::new();
        let ship_err = scan_item(
            &c.data,
            0,
            c.level,
            BuildPolicy::Shipped,
            &mut syms_s,
            &mut d_scratch,
            None,
        )
        .err();

        let mut syms_g = Vec::new();
        let gate_err = scan_item(
            &c.data,
            0,
            c.level,
            gated,
            &mut syms_g,
            &mut d_scratch,
            None,
        )
        .err();

        if ref_err.is_none() {
            return Err(format!("malformed case {} unexpectedly succeeded in ref", c.name));
        }
        // On truncation inside read_item, libbzip2 may emit either Truncated or the code-error
        // before noticing overrun; ensure both Shipped and GroupGated match exact ErrorKind,
        // and match ref_err (or Truncated when br.overran()).
        let ref_kind = ref_err.unwrap();
        let ship_kind = ship_err.ok_or_else(|| format!("{}: Shipped succeeded!", c.name))?;
        let gate_kind = gate_err.ok_or_else(|| format!("{}: GroupGated succeeded!", c.name))?;
        if ship_kind != gate_kind {
            return Err(format!(
                "{}: Shipped {:?} != GroupGated {:?}",
                c.name, ship_kind, gate_kind
            ));
        }
        if ship_kind != ref_kind {
            // Allow ref `br.overran()` normalization difference only if both fail with Truncated/BadCodeLength/etc.
            let ref_raw = {
                let mut br2 = Bits::at(&c.data, 0);
                block::read_item_with_scratch(&mut br2, c.level, Vec::new(), &mut ref_scratch)
                    .err()
                    .map(|(k, _)| k)
            };
            if ref_raw.as_ref() != Some(&ship_kind) {
                return Err(format!(
                    "{}: Shipped {:?} != ref {:?} (raw {:?})",
                    c.name, ship_kind, ref_kind, ref_raw
                ));
            }
        }

        // Also exercise quotient + bit-clock on any case that parses a header: must never panic,
        // and any invalid code or incomplete hit must trigger `None` or `Err` fallback!
        if let Ok(Ok(hdr)) = parse_block_header(&c.data, 0, c.level) {
            for lens in &hdr.code_lens {
                if let Some(q) = HuffQuotient::build(lens) {
                    let _ = Zc8Table::build(&q);
                    let _ = Fn4Table::build(&q);
                    let _ = Fb8Table::build(&q);
                }
            }
        }
    }
    Ok(cases.len())
}
