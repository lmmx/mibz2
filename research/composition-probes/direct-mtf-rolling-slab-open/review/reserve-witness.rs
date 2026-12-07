//! Safe witness for the precondition at direct_mtf.rs:764-766 on bb923006.
//! No unchecked access or decoder execution is performed.
fn main() {
    let mut ll = Vec::<u8>::with_capacity(100_000);
    let max_len = 200_000;
    assert_eq!(ll.capacity(), 100_000);
    // Exact allocation logic from flush_chunk_column_avx2.
    if ll.capacity() < max_len {
        let add = max_len - ll.capacity();
        ll.reserve(add);
    }
    println!("len={} capacity={} max_len={max_len}", ll.len(), ll.capacity());
    assert!(ll.capacity() < max_len, "witness must expose the missing invariant");
    // A literal, 16 RUNB symbols, then a literal yields the in-word total
    // computed by bzhi(after, 17) >> 0: all 17 low bits are one.
    let span = 17usize;
    let total = (1usize << span) - 1;
    assert!(span <= 21 + 1);
    assert!(ll.len() + total <= max_len);
    assert!(ll.len() + total > ll.capacity());
    println!("span={span} raw_write_length={total}: passes block/run guards, exceeds allocation by {} bytes", total - ll.capacity());
    // Correct length-relative reserve establishes the required invariant.
    ll.reserve(max_len - ll.len());
    assert!(ll.capacity() >= max_len);
    println!("length-relative reserve: capacity={} >= {max_len}", ll.capacity());
}
