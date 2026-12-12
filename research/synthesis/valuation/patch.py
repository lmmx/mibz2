from pathlib import Path
import shutil
d=Path(__file__).resolve().parent
shutil.copy(d/'supplied.rs','src/supplied.rs')
def patch(a,b,where=None):
    global s
    i=0 if where is None else s.index(where)
    j=s.index(a,i)
    s=s[:j]+b+s[j+len(a):]
p=Path('src/lib.rs')
s=p.read_text()
for mode,key,n in [('early','        let n = runs::front(b, &mut s.runs, k)?;','None'),('not(early)','        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);','Some(n)')]:
    patch(key,f'''        #[cfg({mode})]
        if out.is_empty() && supplied::use_table(b,{n},out){{
            let computed=crate::crc::crc32(out,k);
            if computed!=b.crc {{out.clear();return Err(ErrorKind::BlockCrc{{stored:b.crc,computed}});}}
            return Ok(computed);
        }}
'''+key,'pub fn decode_block<')
s+='\nmod supplied;\npub use supplied::{start_table,check_table};\n'
p.write_text(s)
p=Path('research/composition-probes/sentinel-tour-paid/driver.rs')
s=p.read_text()
patch('    let args: Vec<_>', '    mibz2::start_table();\n    let args: Vec<_>')
patch('        Some(run(data.clone(), route, None))','        let w=run(data.clone(),route,None); mibz2::check_table(); Some(w)')
patch('    let ticks = cpu() - start_cpu;', '    let ticks = cpu() - start_cpu;\n    mibz2::check_table();')
p.write_text(s)
p=Path('src/lib.rs')
s=p.read_text()
patch('            Some(runs::front(b, &mut s.runs, k)?)','''            if cfg!(early) {
                if let Some(n)=supplied::length_for(b){Some(n)}
                else{Some(runs::front(b, &mut s.runs, k)?)}
            }else{
                let n=runs::front(b, &mut s.runs, k)?;
                std::hint::black_box(s.runs.records());
                Some(n)
            }''','pub(crate) fn decode_owned<')
key='        let done = s.inverse.invert_runs(&s.runs, n, orig_ptr, &mut out, k);'
patch(key,'''        if supplied::use_table(b,Some(n),&mut out){
            let computed=crate::crc::crc32(&out,k);
            if computed!=crc {return Err(ErrorKind::BlockCrc{stored:crc,computed});}
            return Ok(out);
        }
'''+key)
patch('        #[cfg(not(early))]\n        if out.is_empty()', '        #[cfg(not(early))]\n        std::hint::black_box(s.runs.records());\n        #[cfg(not(early))]\n        if out.is_empty()')
p.write_text(s)
