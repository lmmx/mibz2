"""Native paired whole-reader screen. A child per executable. Only one decodes at a time."""
import random,subprocess as sp,sys,os
from pathlib import Path
root,x4,raw,threads,repeats,seed,*arms=sys.argv[1:]
root=Path(root).resolve()
r=random.Random(int(seed))
source=Path('main.rs').read_text().split('    #[cfg(not(stock))]\n    {\n        assert_eq!(run')[0]+'''
    for m in a[4].chars(){
        let mode=m.to_digit(10).unwrap() as usize;
        assert_eq!(run(data,threads,mode,Some(&reference),false),expect);
    }
    drop(reference);
    println!("ready");
    std::io::stdout().flush().unwrap();
    for line in std::io::stdin().lines(){
        let mode:usize=line.unwrap().trim().parse().unwrap();
        assert_eq!(run(data,threads,mode,None,true),expect);
    }
}
'''
assert source.count('fn main()')==1
children={}
spec={}
for a in arms:
 name,mode=a.split(':')
 spec[name]=spec.get(name,'')+mode
for name,modes in spec.items():
 path=root/name
 (path/'shoot.rs').write_text(source)
 sp.run(['rustc','--edition','2021','-C','opt-level=3','-C','target-cpu=native','-C','codegen-units=1',*(['--cfg','stock'] if name=='stock' or (path/'plain').exists() else []),'shoot.rs','--extern','mibz2=libmibz2.rlib','-o','shoot'],check=True,cwd=path)
for name,modes in spec.items():
 proc=sp.Popen([root/name/'shoot',x4,raw,threads,modes],text=True,stdin=sp.PIPE,stdout=sp.PIPE)
 assert proc.stdout.readline().strip()=='ready',name
 children[name]=proc
try:
 for round in range(int(repeats)+1):
  r.shuffle(arms)
  for a in arms:
   name,m=a.split(':')
   child=children[name]
   print(m,file=child.stdin,flush=True)
   result=child.stdout.readline().split()
   assert len(result)==6 and result[0]==m
   if round:print(a,*result[1:],sep='\t',flush=True)
finally:
 for child in children.values():
  child.stdin.close()
  assert child.wait()==0
