"""P66. Replay identical signed events over nominal address alternatives, no decoder."""
from collections import defaultdict,Counter
from pathlib import Path
import csv,subprocess,sys,tempfile
import p13,p39,p60
from profile import save,sha

ROOT=Path(__file__).resolve().parent

def code():
    prefix=(ROOT/"p39_cache.rs").read_text().split('    println!("mode')[0]
    prefix=prefix.replace("fn main() {","fn original() -> Vec<Block> {")+"    data\n}\n"
    rs=(ROOT/"p26_cache.rs").read_text().split("fn model(")[0]+prefix
    rs+=(ROOT/"p55_cache.rs").read_text().split("fn main()")[0]
    rs+=(ROOT/"p66_cache.rs").read_text()
    current=(ROOT/"p60_cache.rs").read_text()
    rs+=current[:current.index("            for mode in [")]
    return rs+'''            for mode in [
                "base","control","commit2","Lreplay","Freplay",
                "Lordinal","Fordinal","Lpair","Fpair","Ljump","Fjump",
                "Fdirect","Lboth"
            ] {
                let mut total=[0usize;6];
                let mut claimed=[0usize;2];
                for (file,pair) in data.iter().zip(&schedules) {
                    let cost=match mode {
                        "control"=>model(std::slice::from_ref(file),align,"direct4",warm),
                        "base"=>trial(file,&pair[0],"inner3",align,warm).unwrap().0,
                        "commit2"=>eager(file,&pair[1],mode,align,warm),
                        _=>{
                            let v=replay(file,&pair[1],mode,align,warm);
                            claimed[0]+=v[6];
                            claimed[1]+=v[7];
                            v[..6].try_into().unwrap()
                        }
                    };
                    for j in 0..6 {total[j]+=cost[j];}
                }
                if mode.starts_with(['L','F']) {
                    assert_eq!(claimed,[if mode.ends_with("replay"){0}else{245713},116078]);
                }
                print!("{mode}\\t{}\\t{}",align[0],warm as usize);
                for value in total {print!("\\t{value}");}
                println!();
            }
        }
    }
}
'''

def main(work,out):
    with tempfile.TemporaryDirectory() as td:
        t=Path(td)
        src=code()
        (t/"p66.rs").write_text(src)
        subprocess.run(["rustc","--edition","2021","-O","-Dwarnings",str(t/"p66.rs"),"-o",str(t/"audit")],check=True)
        p39.records(work,t/"in")
        p60.record(work,t/"events")
        print(sha(src.encode()),sha((t/"events").read_bytes()),flush=True)
        raw=subprocess.check_output([str(t/"audit"),str(t/"in"),str(t/"events")],text=True)
    ctrl={(v["mode"],v["align"],v["warm"]):v for v in p13.table("P60/cache")}
    rows=list(csv.DictReader(raw.splitlines(),delimiter="\t"))
    sums=defaultdict(Counter)
    for row in rows:
        key=mode,a,warm=(row["mode"],row["align"],row["warm"])
        if key in ctrl: assert ctrl[key]==row
        ref=ctrl["commit2",a,warm]
        c=sums[mode,warm]
        c["n"]+=1
        for stage in ("L","F","D"):
            for lev,cost in (("1",1),("2",4)):
                field=stage+lev
                d=int(row[field])-int(ref[field])
                c[lev]+=d
                c[stage]+=d*cost
                c["U"]+=d*cost
    summary=[]
    for (mode,warm),c in sums.items():
        assert c["n"]==3
        summary.append([mode,warm,*[round(c[k]/3,3) for k in ("1","2","L","F","D","U")]])
        if warm=="1" and mode[0] in "LF": print(*summary[-1])
    out.mkdir(parents=True)
    (out/"cache.tsv").write_text(raw)
    save(out/"summary.tsv","mode warm D1 DL L F D U".split(),summary)

if __name__=="__main__":
    main(*map(Path,sys.argv[1:]))
