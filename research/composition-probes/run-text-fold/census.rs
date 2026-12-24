#![forbid(unsafe_code)]
mod anchors;
mod external;
mod feedback;
mod forest;
mod fringe;
mod gapped;
mod grid;
mod halo;
mod lpf;
mod overlap;
mod quotient;
mod rays;
mod subsets;
use mibz2::{
    bits::Bits,
    block::{read_item, Item, BLOCK_MAGIC},
    crc, mtf, rle, runs, Kernels,
};
use std::{collections::HashSet, env, fs};

// Stable-LF control only. No production candidate may use this table.
fn control(l: &[u8], p: usize, expected: u32, k: Kernels) -> (usize, usize) {
    let mut off = [0usize; 257];
    for &c in l {
        off[1 + c as usize] += 1
    }
    for j in 1..257 {
        off[j] += off[j - 1]
    }
    let lf: Vec<_> = l
        .iter()
        .map(|&c| {
            let i = &mut off[c as usize];
            let a = *i;
            *i += 1;
            a as u32
        })
        .collect();
    let mut row = p;
    let mut period = 0;
    let mut buf = vec![0; l.len()];
    for (i, d) in buf.iter_mut().rev().enumerate() {
        *d = l[row];
        row = lf[row] as usize;
        if row == p && period == 0 {
            period = i + 1
        }
    }
    // Plain repeats the forward period, even for non-dividing cycles.
    if period < l.len() && l.len() % period != 0 {
        let n = buf.len();
        buf.copy_within(n - period.., 0);
        for i in period..n {
            buf[i] = buf[i - period]
        }
    }
    let mut out = Vec::new();
    rle::unrle(&buf, &mut out, k).unwrap();
    assert_eq!(crc::crc32(&out, k), expected);
    (period, out.len())
}
#[derive(Clone, Copy)]
struct Run {
    c: u8,
    s: usize,
    t: usize,
    w: usize,
}
fn make(l: &[u8]) -> Vec<Run> {
    let mut r: Vec<Run> = vec![];
    let mut off = [0usize; 257];
    for (i, &c) in l.iter().enumerate() {
        off[1 + c as usize] += 1;
        if let Some(x) = r.last_mut() {
            if x.c == c {
                x.w += 1;
                continue;
            }
        }
        r.push(Run {
            c,
            s: i,
            t: 0,
            w: 1,
        })
    }
    for j in 1..257 {
        off[j] += off[j - 1]
    }
    for x in &mut r {
        x.t = off[x.c as usize];
        off[x.c as usize] += x.w
    }
    r
}
fn count(r: &[Run]) -> [usize; 6] {
    let mut image: Vec<_> = (0..r.len()).collect();
    image.sort_unstable_by_key(|&i| r[i].t);
    let mut bytes = HashSet::new();
    let mut p = 0;
    let mut single = 0;
    let mut b = 0;
    let mut j = 0;
    let mut junction = 0;
    let mut power = 0;
    let mut contexts = Vec::new();
    for &i in &image {
        let a = r[i];
        let mut height = 0;
        loop {
            let y = r[j];
            let lo = a.t.max(y.s);
            let hi = (a.t + a.w).min(y.s + y.w);
            assert!(hi > lo);
            p += 1;
            single += usize::from(hi == lo + 1);
            bytes.insert((a.c, y.c));
            let h = (i ^ j).ilog2_checked();
            height = height.max(h);
            if h == 0 {
                power += 1;
                junction += 1
            } else if hi == lo + 1 {
                junction += 1
            } else {
                contexts.clear();
                let mut x = lo;
                let mut prev = image.partition_point(|&q| r[q].t <= a.s + lo - a.t) - 1;
                let mut next = r.partition_point(|q| q.s <= y.t + lo - y.s) - 1;
                while x < hi {
                    let u = image[prev];
                    let v = next;
                    let left = if u >> (h - 1) == i >> (h - 1) {
                        u
                    } else {
                        r.len()
                    };
                    let right = if v >> (h - 1) == j >> (h - 1) {
                        v
                    } else {
                        r.len()
                    };
                    contexts.push((left, right));
                    let end_u = r[u].t + r[u].w + a.t - a.s;
                    let end_v = r[v].s + r[v].w + y.s - y.t;
                    x = hi.min(end_u).min(end_v);
                    prev += usize::from(x == end_u);
                    next += usize::from(x == end_v);
                }
                contexts.sort_unstable();
                contexts.dedup();
                junction += contexts.len()
            }
            if hi == y.s + y.w {
                j += 1
            }
            if hi == a.t + a.w {
                break;
            }
        }
        b += height;
    }
    assert_eq!(j, r.len());
    [p, single, b, junction, bytes.len(), power]
}
trait Height {
    fn ilog2_checked(self) -> usize;
}
impl Height for usize {
    fn ilog2_checked(self) -> usize {
        (usize::BITS - self.leading_zeros()) as usize
    }
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read(&args[1]).unwrap();
    let mode = &args[2];
    let primary = mode == "train" || mode == "test";
    let k = Kernels::detect();
    let mut ll = Vec::new();
    let mut freq = [0; 256];
    let mut bit = (0..data.len() as u64 * 8 - 48)
        .find(|&i| {
            let mut br = Bits::at(&data, i);
            (br.bits(24) as u64) << 24 | br.bits(24) as u64 == BLOCK_MAGIC
        })
        .unwrap();
    let mut id = 0;
    let mut selected = 0;
    let admissions = args.get(3).is_some_and(|s| s == "admission");
    let crc_only = args.get(3).is_some_and(|s| s == "crc-only");
    let quotient = args.get(3).is_some();
    if admissions || crc_only {
        println!("id,open,n,out,period,records,r,m,crc,marked");
    } else if args.get(3).is_some_and(|x| x == "fringe") {
        fringe::header()
    } else if args.get(3).is_some_and(|x| x == "subsets") {
        subsets::header()
    } else if args.get(3).is_some_and(|x| x == "gapped") {
        gapped::header()
    } else if args.get(3).is_some_and(|x| x == "overlap") {
        overlap::header()
    } else if args.get(3).is_some_and(|x| x == "halo") {
        println!("id,psi,b,depth,n,r,wide,thin,last,coverage,nodes,samples,tests,contacts,letters,all_letters,puts,longputs,fragments,ideal,ideal64,ideal256,visits,single,long,area,probes,pages,psingle,plong,parea")
    } else if args.get(3).is_some_and(|x| x == "grid") {
        println!("id,psi,b,depth,n,r,m,dirty_pages,dirty,ideal,ideal64,tests,extra,success,letters,final_letters,puts16,longputs,visits,dirty_visits,single,long,area")
    } else if args.get(3).is_some_and(|x| x == "feedback") {
        println!("id,rev,method,k,u,edges,pairs,cyclic,largest,sccarea,heap,cuts,feedback,entries,arrivals,widest,joins,splits,opened,leaf,pushes,updates,pieces,nonempty,H,short,long,area")
    } else if args.get(3).is_some_and(|x| x == "anchors") {
        println!("id,lf_first_f,lf_first_copies,lf_first_full,lf_first_bytes,lf_first_checks,lf_first_mins,lf_last_f,lf_last_copies,lf_last_full,lf_last_bytes,lf_last_checks,lf_last_mins,lf_near_f,lf_near_copies,lf_near_full,lf_near_bytes,lf_near_checks,lf_near_mins,lf_whole_f,lf_whole_copies,lf_whole_full,lf_whole_bytes,lf_whole_checks,lf_whole_mins,lf_cold_f,lf_cold_copies,lf_cold_full,lf_cold_bytes,lf_cold_checks,lf_cold_mins,psi_first_f,psi_first_copies,psi_first_full,psi_first_bytes,psi_first_checks,psi_first_mins,psi_last_f,psi_last_copies,psi_last_full,psi_last_bytes,psi_last_checks,psi_last_mins,psi_near_f,psi_near_copies,psi_near_full,psi_near_bytes,psi_near_checks,psi_near_mins,psi_whole_f,psi_whole_copies,psi_whole_full,psi_whole_bytes,psi_whole_checks,psi_whole_mins,psi_cold_f,psi_cold_copies,psi_cold_full,psi_cold_bytes,psi_cold_checks,psi_cold_mins")
    } else if args.get(3).is_some_and(|x| x == "lpf") {
        println!("id,bands,nonempty,pairs,H,lf,lf_lit,lf_multi,lf_long,lf_self,lf_slit,lf_smulti,lf_slong,psi,psi_lit,psi_multi,psi_long,psi_self,psi_slit,psi_smulti,psi_slong")
    } else if args.get(3).is_some_and(|x| x == "rays") {
        println!("id,n,r,u,bands,H,fwd,rev,fmarks,rmarks,fholes,rholes,fmax,rmax,middle,best,count,dual,long,area")
    } else if args.get(3).is_some_and(|x| x == "external") {
        println!("id,open,n,r,u,ok,rounds,arcs,chains,groups,peaks,overlay,material,exits,long,area,plain,mass,peak_live,remaining")
    } else if args.get(3).is_some_and(|x| x == "forest") {
        println!("id,open,round,n,r,q,peaks,mixed,mixed_area,mixed_both,valleys,lanes,overlays,over16,area16,material,depth,fwd,rev");
    } else if quotient {
        println!("id,open,n,r,q,groups,pure,area,intersections,unit,width2,thick,solo,long,longest,r_unit,r_wide,area_long,cycle_runs,covered");
    } else {
        println!("id,open,n,out,period,records,r,m,p,u,b,j,bytes,self");
    }
    loop {
        let mut br = Bits::at(&data, bit);
        let item = read_item(&mut br, 9, Vec::new());
        if br.overran() {
            assert!(!primary);
            break;
        }
        bit = br.bit_pos();
        let block = match item.unwrap() {
            Item::End(_) => {
                let at = bit.div_ceil(8) as usize;
                if data.get(at..at + 4) != Some(b"BZh9") {
                    break;
                }
                bit = (at as u64 + 4) * 8;
                continue;
            }
            Item::Block(block) => block,
        };
        if crc_only {
            println!("{id},0,0,0,0,0,0,0,{},{}", block.crc, block.orig_ptr);
            id += 1;
            continue;
        }
        mtf::mtf(&block, &mut ll, &mut freq, k).unwrap();
        let n = ll.len();
        let mark = block.orig_ptr as usize;
        let r = make(&ll);
        let mut m = 0;
        let mut thick = 0;
        let mut rec = 0;
        for x in &r {
            rec += x.w.div_ceil(127);
            if x.w <= 16 {
                m += x.w
            } else if (x.s..x.s + x.w).contains(&mark) {
                m += 1;
                thick += usize::from(x.s < mark) + usize::from(mark + 1 < x.s + x.w)
            } else {
                thick += 1
            }
        }
        let open = runs::takes_runs(&block)
            && block.syms.len() * 100 < block.max_len * 32
            && rec * 64 >= n
            && rec * 100 < 21 * n
            && (rec * 10 < n || (m <= 256000 && m * 100 <= 27 * n && thick <= 16384));
        if primary && open || !primary && n >= 800000 {
            selected += 1
        }
        if admissions {
            let (period, out) = control(&ll, mark, block.crc, k);
            let price = open && period == n && (mode != "large" || n >= 800000);
            println!(
                "{id},{},{n},{out},{period},{rec},{},{m},{},{}",
                u8::from(price),
                r.len(),
                block.crc,
                block.orig_ptr
            );
        } else if (primary
            && (mode == "test" && (!open || selected > 117)
                || mode == "train" && open && selected <= 117))
            || (!primary && n >= 800000)
        {
            if args.get(3).is_some_and(|x| x == "fringe") {
                fringe::stats(&r, id, open, mark)
            } else if args.get(3).is_some_and(|x| x == "subsets") {
                subsets::stats(&r, id, open, mark)
            } else if args.get(3).is_some_and(|x| x == "gapped") {
                gapped::stats(&r, id, open, mark)
            } else if args.get(3).is_some_and(|x| x == "overlap") {
                overlap::stats(&r, id, open, mark)
            } else if args.get(3).is_some_and(|x| x == "halo") {
                halo::stats(&r, id, open, mark)
            } else if args.get(3).is_some_and(|x| x == "grid") {
                grid::stats(&r, id, open, mark)
            } else if args.get(3).is_some_and(|x| x == "feedback") {
                feedback::stats(&r, id, open)
            } else if args.get(3).is_some_and(|x| x == "external") {
                external::stats(&r, id, open)
            } else if args.get(3).is_some_and(|x| x == "rays") {
                rays::stats(&r, id, open)
            } else if args.get(3).is_some_and(|x| x == "lpf") {
                lpf::stats(&r, id, open, false)
            } else if args.get(3).is_some_and(|x| x == "anchors") {
                lpf::stats(&r, id, open, true)
            } else if args.get(3).is_some_and(|x| x == "forest") {
                forest::profile(&r, id, open)
            } else if quotient {
                println!(
                    "{id},{},{n},{},{}",
                    u8::from(open),
                    r.len(),
                    quotient::census(&r)
                );
            } else {
                let (period, out) = control(&ll, mark, block.crc, k);
                let [p, u, b, j, bytes, s] = count(&r);
                println!(
                    "{id},{},{n},{out},{period},{rec},{},{m},{p},{u},{b},{j},{bytes},{s}",
                    u8::from(open),
                    r.len()
                )
            }
        }
        id += 1;
        if (!primary && (!admissions || mode == "large") && selected == 100)
            || (mode == "train" && selected == 117)
        {
            break;
        }
    }
    if crc_only || (admissions && mode == "all") {
        return;
    }
    if mode == "test" {
        assert_eq!((id, selected), (431, 233))
    } else {
        assert_eq!(selected, if primary { 117 } else { 100 })
    }
}
