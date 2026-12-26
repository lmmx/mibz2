let total=start+4*(nodes as usize+maximum);
if total>edges.len() {
    edges.resize(total,0);
}
let (hdr,live)=edges.split_at_mut(start);
let mut slots=Cells(live.as_chunks_mut::<4>().0);
