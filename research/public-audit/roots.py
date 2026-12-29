"""Measure table hits in the exact release modules.

Only the diagnostic copy in a temporary directory contains the added counters.
Make no timing inference from it. Use the reconstructed starting bits and
check the uninstrumented decoder's end positions and full u16 sequence.
"""
import csv,os,subprocess,sys,tempfile
from pathlib import Path
A=Path(__file__).resolve().parent
I=A/'inventory'
R=A.parents[1]
def git(*args):
    return subprocess.check_output(['git',*args],cwd=R)
def mod(p):
    b=git('show','5678c94bf682455c91e78ab06d4fd605a5ea2119:src/'+p+'.rs')
    assert b==(R/'src'/(p+'.rs')).read_bytes()
    return b.decode()
h=mod('huff')
start=h.index('    pub(crate) fn decode_run<')
end=h.index('    fn decode_entry_slow',start)
part=h[start:end]
sites=[
    ('let e = self.lut[r.peek_live(LUT_BITS) as usize];','crate::probe(e, if $wide {0}else{1});'),
    ('let e = self.lut[r.peek_live(LUT_BITS) as usize];','crate::probe(e, 2);'),
    ('let e = self.lut[r.peek(data, LUT_BITS) as usize];','crate::probe(e, 3);'),
]
at=0
for needle,hook in sites:
    at=part.index(needle,at)+len(needle)
    part=part[:at]+hook+part[at:]
    at+=len(hook)
assert part.count('self.lut[')==len(sites)
tail=h[end:]
needle='let mut br = Bits::of(data, r);'
assert tail.count(needle)==1
tail=tail.replace(needle,'crate::bump(9);'+needle)
h=h[:start]+part+tail
main=r'''
#![allow(dead_code)]
mod bits;
mod block;
mod huff;
use mibz2::ErrorKind;
use std::cell::Cell;
thread_local!{static C:Cell<[usize;10]>=const {Cell::new([0;10])};}
fn bump(i:usize){
    C.with(|c|{let mut counters=c.get();counters[i]+=1;c.set(counters);});
}
fn probe(e:u32,k:usize){
    bump(k);
    let a=e>>30;
    if a!=0 {bump(if k==3{4}else{(a+3) as usize});}
    else if e&huff::SUB_PTR!=0 {bump(7);}
    else if e&huff::EOB_FAST!=0 {bump(8);}
}
fn main(){
    let args:Vec<_>=std::env::args().collect();
    let z=std::fs::read(&args[1]).unwrap();
    let mut sc=block::ScanScratch::default();
    let mut syms=block::SymBuf::default();
    println!("block\tmulti_batch\tsingle_batch\tmulti_tail\tsingle_tail\tones\tpairs\ttriples\tsubptr\teobfast\tcanonical_fallback");
    for row in std::fs::read_to_string(&args[2]).unwrap().lines().skip(1){
        let v:Vec<u64>=row.split('\t').map(|x|x.parse().unwrap()).collect();
        let mut br=bits::Bits::at(&z,v[2]);
        let mut b=mibz2::bits::Bits::at(&z,v[2]);
        let mibz2::block::Item::Block(wide)=mibz2::block::read_item(&mut b,v[33] as u32,vec![]).unwrap() else {panic!()};
        let (block::CompactItem::Block(x),None)=block::read_item_compact_with_scratch(&mut br,v[33] as u32,syms,&mut sc).unwrap() else {panic!()};
        syms=x.syms;
        assert_eq!(x.crc as u64,v[31]);
        assert_eq!(v[4],br.bit_pos());
        assert_eq!(b.bit_pos(),br.bit_pos());
        assert_eq!(wide.syms.last(),Some(&x.eob));
        assert_eq!(wide.syms.len()-1,v[11] as usize);
        let mut rebuilt:Vec<_>=syms.bytes.iter().map(|&d|d as u16).collect();
        for &p in &syms.pos256 {rebuilt[p as usize]=256;}
        assert_eq!(&wide.syms[..rebuilt.len()],rebuilt);
        let a=C.with(|c|c.replace([0;10]));
        print!("{}",v[0]);
        for n in a {print!("\t{n}");}
        println!();
    }
}
'''
with tempfile.TemporaryDirectory() as t:
    q=Path(t)
    for name,s in [('bits',mod('bits')),('block',mod('block')),('huff',h),('main',main)]:
        (q/(name+'.rs')).write_text(s)
    subprocess.run(['rustc','--edition=2021','-C','opt-level=2',q/'main.rs','--extern','mibz2='+str(Path(sys.argv[2]).resolve()),'-o',q/'sample'],check=True)
    with (I/'root-hits.tsv').open('w') as f:
        subprocess.run([q/'sample',sys.argv[1],I/'reconstructed.tsv'],stdout=f,check=True)
def read(p):
    return [{k:int(v) for k,v in r.items()} for r in csv.DictReader(p.open(),delimiter='\t')]
a=read(I/'root-hits.tsv')
r=read(I/'reconstructed.tsv')
assert len(a)==len(r)==431
for row,obs in zip(r,a):
    assert row['block']==obs['block']
    hits=sum(obs[k] for k in ('multi_batch','single_batch','multi_tail','single_tail'))
    assert obs['canonical_fallback']==row['symbol_256']==0
    assert obs['subptr']==row['wide']+1-obs['eobfast']
    assert obs['ones']+obs['pairs']+obs['triples']+obs['subptr']+obs['eobfast']==hits
    assert obs['ones']+2*obs['pairs']+3*obs['triples']+row['wide']==row['huff_syms']
    assert obs['eobfast'] in (0,1)
for label,keys in [('all',range(len(a))),('Open',[i for i,x in enumerate(r) if x['open_path']])]:
    n=sum(r[i]['huff_syms'] for i in keys)
    totals={k:sum(a[i][k] for i in keys) for k in a[0] if k!='block'}
    hits=sum(totals[k] for k in ('multi_batch','single_batch','multi_tail','single_tail'))
    print(label,len(keys),totals)
    print('Total root entries',hits,'pre-end symbols',n,'per root entry',n/hits)
    print('Share in multi-symbol batch',totals['multi_batch']/hits)
    print('Greedy estimate ignoring batch ends',sum(r[i]['packed_model'] for i in keys))
    print('Actual lengths >10',sum(r[i]['wide'] for i in keys))
    print('Used groups and runs',sum(r[i]['used_groups'] for i in keys),sum(r[i]['runs_of_selectors'] for i in keys))
