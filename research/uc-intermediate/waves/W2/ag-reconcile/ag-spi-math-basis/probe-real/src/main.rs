//! Reconciliation driver (this reader's code): runs the checkpoint probe's own functions,
//! included verbatim from `probe_fns.rs` (= checkpoint probe/src/main.rs lines 21-725, sha256 recorded
//! in the reconciliation note), on real campaign captures (UC_DATA/<sset>/bNNNN.L + manifest primary).
//! Prints one JSON line per block. No timing is taken: counts only (E0).
#![forbid(unsafe_code)]
#![allow(dead_code, unused_imports)]

include!("probe_fns.rs");

fn manifest(dir: &str) -> HashMap<usize, (usize, usize)> {
    let txt = fs::read_to_string(format!("{dir}/manifest.tsv")).expect("manifest");
    let mut lines = txt.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let io = head.iter().position(|h| *h == "ord").unwrap();
    let inn = head.iter().position(|h| *h == "n").unwrap();
    let ip = head.iter().position(|h| *h == "primary").unwrap();
    let mut m = HashMap::new();
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        m.insert(f[io].parse().unwrap(), (f[inn].parse().unwrap(), f[ip].parse().unwrap()));
    }
    m
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let data = std::env::var("UC_DATA").expect("UC_DATA");
    let sset = &args[1];
    let sep = args[2].as_bytes()[0];
    let dir = format!("{data}/{sset}");
    let man = manifest(&dir);
    for a in &args[3..] {
        let id: usize = a.parse().unwrap();
        let (n, p) = man[&id];
        let l = fs::read(format!("{dir}/b{id:04}.L")).expect("L");
        let t = fs::read(format!("{dir}/b{id:04}.T")).expect("T");
        assert_eq!(l.len(), n);
        let (runs, _) = runs_of(&l);
        let r = runs.len();
        // raw psi walk from p against the captured T (capture convention: T[t] = F[x_t], x_{t+1} = psi[x_t])
        let (f, _lf, psi) = build_lf_psi(&l);
        let mut cur = p;
        let mut walk_eq_t = true;
        for k in 0..n {
            if f[cur] != t[k] { walk_eq_t = false; break; }
            cur = psi[cur];
        }
        let xs = eval_spi(&l, p, sep, false).expect("eval X");
        let ys = eval_spi(&l, p, sep, true).expect("eval Y");
        let (edges, gamma, rice, varint, raw) = measure_monotone_bucket_entropy(&l);
        let pk = count_psi_k_pieces(&l, 4);
        let st = |s: &SpiStats| format!(
            "{{\"V\":{},\"pieces_max\":{},\"words\":{},\"Lam\":{},\"trie_nodes\":{},\"strict_prefixes\":{},\"nfrag_suffix\":{},\"cells_bwd\":{},\"cells_fwd\":{},\"sum_rawlen\":{},\"spi_single\":{},\"full_single\":{},\"exact\":{},\"g1\":{}}}",
            s.v, s.pieces_max, s.words_distinct, s.lambda_bytes, s.trie_nodes, s.strict_prefixes, s.n_frag_suffix,
            s.cells_bwd, s.cells_fwd, s.psi_sum_rawlen, s.spi_single_cycle, s.full_single_cycle, s.exact_match, s.g1_star_triggered);
        println!(
            "{{\"sset\":\"{sset}\",\"id\":{id},\"n\":{n},\"p\":{p},\"r\":{r},\"walk_eq_T\":{walk_eq_t},\"X\":{},\"Y\":{},\"bip_edges\":{edges},\"gamma_bpr\":{gamma:.4},\"rice_bpr\":{rice:.4},\"varint_bpr\":{varint:.4},\"raw_bpr\":{raw:.2},\"psi_k_pieces\":[{},{},{},{}]}}",
            st(&xs), st(&ys), pk[0], pk[1], pk[2], pk[3]
        );
    }
}
