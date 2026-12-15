thread_local!{static STATS:std::cell::Cell<[u64;4]>=const{std::cell::Cell::new([0;4])};}
fn add_counts(x:[u64;4]){
    STATS.with(|v|{let mut y=v.get();for i in 0..4{y[i]+=x[i];}v.set(y);});
}
fn adversarial(input:&[u8]){
    let block=scan(input).map(Result::unwrap).find(|b|b.end_bit-b.start_bit>60000).unwrap();
    let end=block.end_bit.div_ceil(8) as usize; let start=(block.start_bit/8) as usize-4;
    let bit=32+(block.start_bit&7);
    PROVE.store(true,std::sync::atomic::Ordering::Relaxed);
    let n=(end+16).min(input.len())-start;
    let mut src=input[start..start+n].to_vec();
    let run=|stream:&[u8]|{
        let mut br=crate::bits::Bits::at(stream,bit);
        let mut work=block::ScanScratch::default();
        let got=block::read_item_compact_with_scratch(&mut br,9,Default::default(),&mut work);
        match got {
            Ok((block::CompactItem::Block(b),_))=>println!("b {} {} {} {}",br.bit_pos(),b.orig_ptr,b.syms.bytes.len(),b.syms.pos256.len()),
            Ok((block::CompactItem::End(v),_))=>println!("e {} {v}",br.bit_pos()),
            Err((kind,_))=>println!("err {} {kind:?}",br.bit_pos()),
        }
    };
    run(&src);
    for j in (4..n).step_by(137){run(&src[..j]);}
    let mut x=39835826u64;
    for i in 0..768{
        x^=x<<13;x^=x>>7;x^=x<<17;
        let pos=4+x as usize%(if i%3==0{(n-4).min(512)}else{n-4});
        let mask=1<<((x>>47)&7);
        src[pos]^=mask;
        run(&src);
        src[pos]^=mask;
    }
    STATS.with(|v|eprintln!("adverse books, checks, accepted, deferred {:?}",v.get()));
    eprintln!("adverse len={n} tests={}",769+(n-4).div_ceil(137));
}
