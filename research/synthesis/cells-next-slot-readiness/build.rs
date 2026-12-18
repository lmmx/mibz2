//! The Cells kernel exactly as MONODROMY 1 left it: examples/rauzy.rs, checked against the
//! digest it has carried since #351 (`eff14da0...`, also in the cells-live evidence), with
//! only its inner doc comments (`//!`) turned into plain comments so that it can be
//! `include!`d into a module. No code line is changed.
use std::{env, fs, path::Path};

const SOURCE: &str = "../../../examples/rauzy.rs";
const SHA256: &str = "eff14da07eef398780c7d95fe1b0cb0612715b0136b77dc98c8ed3f12fdf8545";

fn main() {
    println!("cargo:rerun-if-changed={SOURCE}");
    let text = fs::read_to_string(SOURCE).expect("read examples/rauzy.rs");
    let got = sha256_hex(text.as_bytes());
    assert_eq!(got, SHA256, "examples/rauzy.rs is not the pinned kernel");
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("//!") {
            out.push_str("//");
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    let dest = Path::new(&env::var("OUT_DIR").unwrap()).join("rauzy_kernel.rs");
    fs::write(dest, &out).unwrap();
    // Observations only: every original unsafe read/write remains textually unchanged.
    let start = out.find("    fn induce_cells<const COUNT: bool>").unwrap();
    let end = start
        + out[start..]
            .find("    /// The block from the induction by cells")
            .unwrap();
    let mut observed = out[start..end].to_owned();
    observed = once(
        &observed,
        "(&mut self)",
        "(&mut self, audit: &mut super::Audit)",
    );
    observed = once(&observed,
        "                    // the cell's word, A's then B's: as bytes, and as a rule; one is kept",
        "                    let probe = audit.before(&self.buf, na, nb, ra, rb, ts, bs, ft, fb);\n                    // the cell's word, A's then B's: as bytes, and as a rule; one is kept");
    for name in ["nb", "na"] {
        let needle = format!("                        let s = {name};");
        let replacement =
            format!("                        audit.after(&self.buf, probe);\n{needle}");
        observed = once(&observed, &needle, &replacement);
    }
    // The unused example driver calls the method too. Keep that original API and
    // give only the observational method a different name.
    observed = once(&observed, "fn induce_cells<", "fn observe_cells<");
    let mut instrumented = out;
    instrumented.insert_str(end, &observed);
    let dest = Path::new(&env::var("OUT_DIR").unwrap()).join("observed_kernel.rs");
    fs::write(dest, instrumented).unwrap();
}

fn once(text: &str, old: &str, new: &str) -> String {
    assert_eq!(text.matches(old).count(), 1, "instrumentation anchor {old}");
    text.replacen(old, new, 1)
}

/// SHA-256 (FIPS 180-4), so the build needs no dependency
fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes(chunk[4 * i..4 * i + 4].try_into().unwrap());
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}
