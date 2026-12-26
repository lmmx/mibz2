"""F11. New immutable upstream default, same archived fixtures and decisions."""
import argparse
from collections import Counter
import csv
import hashlib
import json
import subprocess as sp

import census
from check import C07, C07_RAW
from codegen import compile_driver, extract, functions
from control import TRAIN
from grouped import C06
from lab import CARGO_FILES, FLAGS, HERE, HOME, RAW, RUST, WIKI, build, digest, edit, run, unpack
from machine import find, short_path
from routes import crc_cycles
from wire import C05

NOW="1e842bc17d6df7b4390ad546ab805a904e9376f2"
CORPORA={"wikidata":(WIKI,RAW),"c07":(C07,C07_RAW),"c06":C06[-2:],"c05":C05[-2:]}


def observe(src):
    # Reuse the old observer, varying only its source archive.
    saved=census.BASE
    try:
        census.BASE=NOW
        census.instrument(src)
    finally:
        census.BASE=saved
    root=src/"src"
    seal=root/"open/endpoint/out_scratch_flat.rs"
    edit(seal,"        let live_nodes_words = L::STRIDE * e.nodes as usize;", """
        if collect_meta {
            crate::sq::inc("sq_seals",1);
            crate::sq::inc("sq_retained",stats.retained);
            crate::sq::inc("sq_allocated",e.nodes as usize);
            crate::sq::inc("sq_most",most);
            crate::sq::inc("sq_steps",stats.steps);
        }
        let live_nodes_words = L::STRIDE * e.nodes as usize;""")
    edit(seal,"            rle_meta.valid = true;","""            rle_meta.valid = true;
            crate::sq::inc("sq_bands",bands.len());
            for b in bands.iter() {
                let code=b.code() as usize;
                match lens[code] {
                    1 => crate::sq::inc("sq_literal_bands",1),
                    LONG => crate::sq::inc("sq_long_bands",1),
                    _ => crate::sq::inc("sq_short_bands",1),
                }
            }""")
    interval=root/"open/interval_rle.rs"
    edit(interval,'crate::sq::inc("scan_windows", 1);',
         '''crate::sq::inc("scan_windows", 1);
        if len > 64 { crate::sq::inc("sq_windows65",1); }
        if len > 128 { crate::sq::inc("sq_windows129",1); }''')
    edit(interval,"    (has_int << 3) | suff","""
    let crossed = bytes[..len-1].windows(4).any(|w| w.iter().all(|&b|b==w[0]));
    let suffix = bytes.iter().rev().take_while(|&&b| b==bytes[len-1]).take(4).count();
    assert_eq!(crossed, has_int!=0);
    assert_eq!(suffix, suff as usize);
    crate::sq::inc("sq_verified",1);
    if len>64 {
        crate::sq::inc("sq_words65",1);
        crate::sq::inc("sq_bytes65",len);
        crate::sq::inc("sq_int65",crossed as usize);
        crate::sq::inc("sq_vec65",len.div_ceil(16));
        crate::sq::inc("sq_part65",usize::from(len%16!=0));
    }
    if len>128 {
        crate::sq::inc("sq_words129",1);
        crate::sq::inc("sq_bytes129",len);
        crate::sq::inc("sq_int129",crossed as usize);
        crate::sq::inc("sq_vec129",len.div_ceil(16));
        crate::sq::inc("sq_part129",usize::from(len%16!=0));
    }
    (has_int << 3) | suff""")
    edit(root/"placed/contiguous.rs","    drop(direct);\n    let keys: BTreeSet<_>",
         """    drop(direct);
    assert!(crate::decode_parallel(&src,10).unwrap()==want);
    let keys: BTreeSet<_>""")


def compare(folder,ref):
    def table(path):
        with (path/"rows.tsv").open() as f:
            return list(csv.DictReader(f,delimiter="\t"))
    a=table(folder)
    b=table(ref)
    assert len(a)==len(b)
    for trial,old in zip(a,b):
        assert {k:v for k,v in trial.items() if not k.startswith("sq_")}==old
    new={f.name for f in folder.glob("*.bin")}
    assert new=={f.name for f in ref.glob("*.bin")}
    sha=hashlib.sha256()
    for key in sorted(new):
        data=(folder/key).read_bytes()
        assert data==(ref/key).read_bytes()
        sha.update(hashlib.sha256(data).digest())
    return dict(blocks=len(a),programs=len(new),prior=digest(ref/"rows.tsv"),
                extended=digest(folder/"rows.tsv"),trace=sha.hexdigest())


def counts(layouts,corpora,existing=False):
    src=HOME/"current-census"
    if not existing:
        observe(src)
    result={}
    for layout in layouts:
        exe=(src/("target-"+layout)/"release/examples/sq_census" if existing
             else build(src,"sq_census",layout))
        scores={}
        for name in corpora:
            stream=HOME/(name+".bz2")
            raw=HOME/(name+".raw")
            assert (digest(stream),digest(raw))==CORPORA[name]
            folder=HOME/f"current-{name}-{layout}"
            folder.mkdir(exist_ok=True)
            res=run(exe,stream,raw,folder,stdout=sp.PIPE)
            check=compare(folder, HOME/f"trace-{name}-{layout}")
            scores[name]=dict(stdout=res.stdout.decode().strip(),**check)
            if layout!=layouts[0]:
                assert scores[name]==result[layouts[0]]["corpora"][name]
            print(json.dumps(dict(rev=NOW,layout=layout,corpus=name,binary=digest(exe),
                                  **scores[name])), flush=True)
        result[layout]=dict(sha=digest(exe),corpora=scores)


def code(layouts):
    src=HOME/"current-code"
    unpack(src,NOW,*CARGO_FILES)
    control=json.loads((HERE/"results/codegen.json").read_text())
    for layout in layouts:
        exe=compile_driver(src,layout)
        prev=HOME/"code-control"/("target-"+layout)/"release/sq_driver"
        assert digest(prev)==control["arms"]["control-"+layout]["sha256"]
        d=HOME/f"current-code-{layout}"
        d.mkdir(exist_ok=True)
        a=extract(exe,d)
        b=extract(prev,HOME/f"control-{layout}")
        for k,v in a.items():
            v["same_normalized"]=v.pop("normalized")==b[k]["normalized"]
        syms=functions(exe)
        spath=short_path(find(syms,"spell_inline_long_avx2"))
        crc=crc_cycles(find(syms,"crc::clmul_update"))
        assert crc
        print(json.dumps(dict(pin=NOW,layout=layout,flags=FLAGS[layout],rustc=RUST,
                              sha=digest(exe),hot=a,short=spath,crc=crc)),flush=True)


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("phase",choices=("counts","code"))
    p.add_argument("--layout",nargs="+",choices=FLAGS,default=list(FLAGS))
    p.add_argument("--corpus",nargs="+",choices=CORPORA,default=list(CORPORA))
    p.add_argument("--existing",action="store_true")
    args=p.parse_args()
    if args.phase=="code":
        code(args.layout)
    else:
        counts(args.layout,args.corpus,args.existing)
