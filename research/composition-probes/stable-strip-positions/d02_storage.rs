let keep=tape.stop+32;
if tape.v.len()<keep+8*(nodes as usize+maximum) {
    return None;
}
let (bytes,tail)=tape.v.split_at_mut(keep);
let tape=FlatSlice{v:bytes,limit:keep-32,..tape};
let mut slots=Cells(tail.as_chunks_mut::<8>().0);
let live=e.a.as_chunks::<4>().0;
