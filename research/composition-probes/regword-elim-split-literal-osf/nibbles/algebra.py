"""Test the staged page writers over all addresses and every partial position."""
import subprocess

from stage import OUT

MAIN = r"""
fn main() {
    let mut batch = [0u16; QUANTUM];
    let mut page = [0u8; Q_BYTES];
    let mut n = 0usize;
    for pos in 0..QUANTUM {
        for code in 0..4096u16 {
            for (j, item) in batch.iter_mut().enumerate() {
                *item = if j == pos {code} else {
                    match (j + code as usize) % 5 {
                        0 => 0,
                        1 => 255,
                        2 => 256,
                        3 => 4095,
                        _ => 0x807,
                    }
                };
            }
            store(&batch, &mut page);
            check(&batch, &page);
            batch[pos + 1..].fill(0);
            store(&batch, &mut page);
            check(&batch, &page);
            n += 2;
        }
    }
    println!("exhaustive={n}");
}
"""

NIB = r"""
fn check(batch: &[u16; QUANTUM], q: &[u8; Q_BYTES]) {
    let mut recovered: [u16; QUANTUM] = std::array::from_fn(|i| q[i] as u16);
    for start in [0, 16] {
        let mut h = u64::from_le_bytes(q[32 + start/2..40 + start/2].try_into().unwrap());
        while h != 0 {
            let shift = h.trailing_zeros() & !3;
            let i = (shift >> 2) as usize;
            let tag = (h >> shift) & 15;
            h ^= tag << shift;
            recovered[start + i] += tag as u16 * 256;
        }
    }
    assert_eq!(batch, &recovered);
}
"""

PAIR = r"""
fn check(batch: &[u16; QUANTUM], q: &[u8; Q_BYTES]) {
    let mut recovered: [u16; QUANTUM] = std::array::from_fn(|i| q[i] as u16);
    let even = u64::from_le_bytes(q[32..40].try_into().unwrap());
    let odd = u64::from_le_bytes(q[40..48].try_into().unwrap());
    let mut events = (markers(even) >> 2) | markers(odd);
    while events != 0 {
        let i = (events.trailing_zeros() >> 1) as usize;
        events &= events - 1;
        let tag = if i & 1 == 0 { even } else { odd } >> ((i / 2) * 4);
        assert_ne!(tag & 15, 0);
        recovered[i] += (tag as u16 & 15) * 256;
    }
    assert_eq!(batch, &recovered);
}
"""

if __name__ == "__main__":
    for arm in ("nib", "pairs"):
        folder = OUT / f"{arm}-direct-plain"
        text = (folder / "src/open/out_tail_tour.rs").read_text()
        i = text.index("fn store(")
        end = text.index("struct Dictionary" if arm == "nib" else "impl Dictionary", i)
        body = ("#![forbid(unsafe_code)]\nconst Q_BYTES:usize=48;\nconst QUANTUM:usize=32;\n"
                + text[i:end] + MAIN + (NIB if arm == "nib" else PAIR))
        (folder / "algebra.rs").write_text(body)
        subprocess.run(["rustc", "--edition=2021", "-O", "algebra.rs"], cwd=folder, check=True)
        print(arm, subprocess.check_output(["./algebra"], cwd=folder).decode().strip(), flush=True)
