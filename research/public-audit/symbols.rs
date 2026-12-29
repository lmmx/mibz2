use mibz2::{bits::Bits, block::{read_item,Item},bwt::Plain,Kernels,decode,decode_with,decode_parallel};
fn main(){
    for name in ["full","abc1","abc63","abc64","abc1023","abc1024"]{
        let z=std::fs::read(format!("{name}.bz2")).unwrap();
        let mut b=Bits::at(&z,32);
        let Item::Block(x)=read_item(&mut b,9,vec![]).unwrap() else {panic!()};
        let output=decode(&z).unwrap();
        assert_eq!(decode_parallel(&z,4).unwrap(),output);
        assert_eq!(decode_with::<Plain>(&z,Kernels::scalar()).unwrap(),output);
        assert_eq!(x.syms.last(),Some(&x.eob));
        let extra=x.syms[..x.syms.len()-1].iter().filter(|&&v|v==256).count();
        if name=="full" {
            assert_eq!(x.eob,257);
            assert!(extra>=128);
            assert_eq!(output.len(),256);
        }else{
            assert_eq!(x.syms,[3,2,3,4]);
            assert_eq!(output,b"abc");
        }
        println!("{name} u16 symbols {} eob {} 256s {extra} end {} CRC {:08x}",x.syms.len(),x.eob,b.bit_pos(),x.crc);
    }
}
