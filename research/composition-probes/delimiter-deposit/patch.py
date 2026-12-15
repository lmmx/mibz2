from pathlib import Path
HERE=Path(__file__).resolve().parent

def add(r,setup,step,variant):
    s=r.read_text()
    j=s.index('pub(crate) fn split_front')
    k=s.index('#[cfg(target_arch = "x86_64")]',j)
    fun=s[j:k]
    fun=fun.replace('fn split_front','fn deposit_front')
    fun=fun.replace('let n=unsafe { split_avx2(b,&b.syms.bytes,f) }?;', '''unsafe { deposit(b,&b.syms.bytes,f) }?;
        let n=unsafe {dense_step(b,f)}?;''')
    assert 'split_avx2' not in fun
    first=s[k:s.index('    let end = m;',k)]
    first=first.replace('fn split_avx2','fn deposit').replace('Option<usize>','Option<()>').replace('    use std::mem::MaybeUninit;','')
    table=(HERE/'table.rs').read_text()
    dep=(HERE/'deposit.rs').read_text()
    if variant=="ahead":
        table=(HERE/'ahead_table.rs').read_text()
        dep=(HERE/'ahead.rs').read_text()
    price=(HERE/'price.rs').read_text().replace('SETUP',setup).replace('ADVANCE',step)
    r.write_text(s+'\n'+table+'\n'+fun+'\n'+first+dep+'\n'+price)
