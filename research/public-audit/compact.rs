// Compile from the same unmodified files as the public crate. This way
// private observations do not need patched library code or a new Cargo feature.
#![allow(dead_code)]
#[path="../../src/bits.rs"] mod bits;
#[path="../../src/huff.rs"] mod huff;
#[path="../../src/block.rs"] mod block;
use mibz2::ErrorKind;
fn main(){
    let mut scratch=block::ScanScratch::default();
    let mut reuse=block::SymBuf::default();
    for name in ["full","abc1","abc63","abc64","abc1023","abc1024"]{
        let z=std::fs::read(format!("{name}.bz2")).unwrap();
        let mut br=bits::Bits::at(&z,32);
        let (block::CompactItem::Block(x),None)=block::read_item_compact_with_scratch(&mut br,9,reuse,&mut scratch).unwrap() else { panic!() };
        let mut s=x.syms;
        let mut public=mibz2::bits::Bits::at(&z,32);
        let mibz2::block::Item::Block(wide)=mibz2::block::read_item(&mut public,9,vec![]).unwrap() else { panic!() };
        assert_eq!(br.bit_pos(),public.bit_pos());
        let mut out:Vec<u16>=s.bytes.iter().map(|&v|u16::from(v)).collect();
        for &i in &s.pos256 {
            assert_eq!(s.bytes[i as usize],255);
            out[i as usize]=256;
        }
        out.push(x.eob);
        assert_eq!(wide.syms,out);
        println!("{name} compact len {} positions {} wide bytes {} compact bytes {} position capacity {}",s.bytes.len(),s.pos256.len(),2*wide.syms.len(),s.byte_len(),s.pos256.capacity());
        if name=="full" {
            assert_eq!(s.byte_len(),1276);
        }else{
            assert!(s.pos256.is_empty());
            assert!(s.pos256.capacity()>0);
        }
        s.clear();
        reuse=s;
    }
    // Cross-check all ten-bit prefixes of the little table, independent of
    // speculative batch execution. The test uses all three builder settings.
    let codes=["00","01","10","110","111"];
    for k in 1..=3 {
        let mut book=huff::Huff::default();
        book.build_into(&[2,2,2,3,3],k>=2,k==3);
        for (i,&e) in book.lut.iter().enumerate() {
            let bits=format!("{i:010b}");
            let (mut at,mut symbols)=(0,Vec::new());
            while symbols.len()<k {
                let Some(s)=codes.iter().position(|w|bits[at..].starts_with(w)) else {break};
                if s==4 {break}
                at+=codes[s].len();
                symbols.push(s as u32);
            }
            if symbols.is_empty(){assert_eq!(e,huff::EOB_FAST|3);continue}
            assert_eq!((e>>30) as usize,symbols.len());
            assert_eq!((e&63) as usize,at);
            for (j,v) in symbols.iter().enumerate(){assert_eq!(*v,(e>>(6+8*j))&255)}
            if bits=="1101011011" {println!("K={k} {bits} emits {symbols:?}, consumes {at} bits");}
        }
    }
    println!("1024 prefixes x 3 settings agree with sequential parsing");
}
