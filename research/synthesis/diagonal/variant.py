import pathlib,sys
d=pathlib.Path(__file__).resolve().parent
s=(d/'native.rs').read_text().split('fn scatter(')[0]
s=s.replace('sum::<U>() > 1024','sum::<U>() > 2048')
s=s.replace('    for &r in raw {\n        let a = (r >> 8) as usize;\n        let w = (r & 255) as U;\n        let f = cur[a];\n        cur[a] += w;\n        let stop', '''    let mut idx=0;
    while idx<raw.len() {
        let r=raw[idx];idx+=1;
        let a=(r>>8) as usize;
        let mut w=(r&255) as U;
        if w==127 {
            while idx<raw.len() && (raw[idx]>>8) as usize==a {
                w+=(raw[idx]&255) as U;idx+=1;
            }
        }
        let f=cur[a];cur[a]+=w;
        let stop''')
assert 'let mut idx=0' in s
s=s.replace('tag = 256;','tag = h as U;').replace('tag = h as U;\n                big = false;', 'tag = 256;\n                big = false;')
s=s.replace('Patch { byte: 0, n: 0 }','Patch { byte: letter(c,p) as U, n: 1 }')
s=s.replace('root: letter(c, p) as U,','').replace('    root: U,\n    expect:', '    expect:')
s=s.replace('The last arrival is p, whose label was paid first.', 'The incoming edge of p is the first step.')
assert 'n: 1 }' in s and 'tag = 256;' in s
print(s+(d/'direct.inc').read_text())
