// Diagnostics run only inside a disposable one-worker build after the
// actual successful settlement. No substitute can enter a timed decode.
struct Piece {
    bytes: Vec<u8>,
    edits: Vec<Run>,
    top: Option<usize>,
    last: bool,
}

#[inline(never)]
fn time<const MODE: u8>(
    pieces: &[Piece], n: usize, want: &[u8], crc: u32,
    k: Kernels, out: &mut Vec<u8>, hits: &mut Vec<Run>,
) -> u128 {
    use std::{hint::black_box, time::Instant};
    let mut st = Cursor::new(Status::Armed(k), std::mem::take(hits));
    let mut d = 0usize;
    let start = Instant::now();
    if MODE == 5 {
        out[..want.len()].copy_from_slice(black_box(want));
        st.reg = crc::update_with(!0, &out[..want.len()], k);
        d = want.len();
    } else if MODE == 6 {
        for p in pieces {
            out[d..d+p.bytes.len()].copy_from_slice(black_box(&p.bytes));
            d += p.bytes.len();
        }
        assert_eq!(d,n);
        out.truncate(n);
        st.reg = !crate::rle::unrle_in_place(out,&mut st.found,&mut vec![],k).unwrap();
        d = out.len();
    } else {
        for p in pieces {
            let end = d + p.bytes.len();
            out[d..end].copy_from_slice(black_box(&p.bytes));
            d = end;
            assert!(st.settle::<MODE>(out,&mut d,p.top,n,p.last,&p.edits));
        }
    }
    black_box((&out[..d],st.reg));
    let elapsed = start.elapsed().as_nanos();
    assert_eq!(&out[..d],want);
    if !matches!(MODE,3|4) { assert_eq!(st.reg,crc); }
    out.resize(n+512,0);
    *hits=st.found;
    elapsed
}

fn profile(pieces: &[Piece], n: usize, want: &[u8], crc: u32, k: Kernels) {
    use std::io::Write;
    let mut out = vec![0; n+512];
    let mut hits = vec![];
    let mut row = format!("{} {} {}",n,pieces.len(),pieces.iter().map(|p|p.edits.len()).sum::<usize>());
    for round in 0..=9usize {
        let mut results = [0;6];
        for j in 0..6 {
            let i = if round%2==0 {(j+round+n)%6} else {(5-j+round+n)%6};
            let f = [time::<1>,time::<2>,time::<3>,time::<4>,time::<5>,time::<6>][i];
            results[i]=f(pieces,n,want,crc,k,&mut out,&mut hits);
        }
        if round>0 { for t in results { row.push_str(&format!(" {t}")); } }
    }
    writeln!(std::io::stderr().lock(),"{row}").unwrap();
}
