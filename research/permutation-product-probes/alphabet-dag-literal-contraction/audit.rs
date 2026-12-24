//! Compare the two frozen K=3 predicates on the same rows, without
//! timing. The real benchmark builder also has to match every packed
//! edge and the n-byte marked prefix.
#![forbid(unsafe_code)]

use super::*;

#[derive(Clone, Copy, Default)]
struct Counts {
    blocks: usize,
    m: usize,
    lit: usize,
    nl_up: usize,
    nl_extra: usize,
    tails: usize,
    crossed: usize,
    alt: usize,
}

impl Counts {
    fn record(self, name: &str) -> [usize; 3] {
        let ordered = self.m - self.lit - self.nl_up;
        let actual = ordered - self.nl_extra;
        println!(
            "DAG {name} {} {} {} {} {} {} {} {} {} {} {:.6} {:.6} {:.6}",
            self.blocks,
            self.m,
            self.lit,
            self.nl_up,
            self.nl_extra,
            ordered,
            actual,
            self.tails,
            self.crossed,
            self.alt,
            100. * self.alt as f64 / self.m as f64,
            8. * actual as f64 / (6. * self.m as f64),
            8. * actual as f64 / (4. * self.m as f64)
        );
        [self.m, ordered, actual]
    }

    fn add(&mut self, b: &BlockInput, order: &[u8; 256]) {
        let mut rho = [usize::MAX; 256];
        for (rank, &a) in order.iter().enumerate() {
            assert_eq!(std::mem::replace(&mut rho[a as usize], rank), usize::MAX);
        }
        let n = b.m;
        let mut psi = vec![n; n];
        let mut symbol = vec![0u16; n];
        let mut last = vec![0usize; n];
        for a in 0..256 {
            for p in &b.bands[b.cursors[a] as usize..b.cursors[a + 1] as usize] {
                for i in 0..p.len as usize {
                    let x = p.dst as usize + i;
                    let y = b.q_data[(b.q_off[a] + p.q_off) as usize + i] as usize;
                    assert_eq!(std::mem::replace(&mut psi[x], y), n);
                    symbol[x] = p.code;
                    last[y] = a;
                }
            }
        }

        // All panels in this receipt have a full marked cycle.
        // The Lean theorem independently covers disconnected inputs.
        let mut x = b.p_kept;
        let mut path = Vec::with_capacity(n);
        let mut length = 0usize;
        for _ in 0..n {
            assert!(path.is_empty() || x != b.p_kept);
            path.push(x);
            if x != b.p_kept && symbol[x] < 256 {
                length += 1;
            } else {
                self.alt += length.div_ceil(2);
                length = 0;
            }
            x = psi[x];
        }
        assert_eq!(x, b.p_kept);
        self.alt += length.div_ceil(2);
        self.blocks += 1;
        self.m += n;

        let mut edges = vec![0; n];
        wire_dag_k3(
            b,
            order,
            false,
            &mut edges,
            &mut vec![0; n.div_ceil(64)],
            &mut [],
        );
        let mut depth = vec![0usize; n];
        let mut hidden = 0;
        // Reverse the tour, not the alphabet. The mark never disappears,
        // so this order finalizes every suffix before its predecessor.
        for &u in path.iter().rev() {
            let v = psi[u];
            let lit = symbol[u] < 256;
            if lit {
                assert_eq!(symbol[u] as usize, last[v]);
            }
            if v != b.p_kept && symbol[v] < 256 && depth[v] < 3 {
                let up = rho[last[v]] < rho[symbol[v] as usize];
                if !lit || up {
                    hidden += 1;
                    depth[u] = depth[v] + 1;
                    if lit {
                        self.lit += 1;
                    } else {
                        self.nl_up += usize::from(up);
                        self.nl_extra += usize::from(!up);
                        self.tails += depth[u];
                        let j = symbol[u] as usize - 256;
                        let w = (b.dict_off[j + 1] - b.dict_off[j]) as usize;
                        self.crossed += usize::from(w <= 16 && w + depth[u] > 16);
                    }
                }
            }
            let mut y = v;
            let mut bytes = 0u64;
            for i in 0..depth[u] {
                assert!(symbol[y] < 256);
                bytes |= (symbol[y] as u64) << (8 * i);
                y = psi[y];
            }
            let e = edges[u];
            assert_eq!(unpack_is_nl(e), !lit);
            assert_eq!(unpack_target(e), y);
            if lit {
                assert_eq!((e >> 21) & 7, depth[u] as u64);
                assert_eq!(e >> 24, u64::from(symbol[u]) | (bytes << 8));
            } else {
                assert_eq!((e >> 21) & 3, depth[u] as u64);
                assert_eq!((e >> 23) & 65535, symbol[u] as u64);
                assert_eq!(e >> 39, bytes);
            }
        }
        let mut out = vec![0; b.n + 8];
        assert_eq!(chase_emit_dag(b, &edges, &mut out), n - hidden);
        assert_eq!(&out[..b.n], &b.ref_out);
    }
}

#[test]
#[ignore = "needs DAG_PANEL with the pinned windows and c00,c07 slices"]
fn matched_rows() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let panel = std::path::PathBuf::from(std::env::var_os("DAG_PANEL").unwrap());
    let (order, _) = load_order_frozen(&root.join("order-frozen.tsv"));
    let is_open = load_open_block_ids(&root.join("../../cost-map/results/block-costs.tsv"));
    println!("DAG set blocks m lit nl_up nl_extra strict_left packed_left nl_bytes would_cross16 alt alt_pct bytes_vs_6 bytes_vs_4");
    let (mut train, mut held) = (Counts::default(), Counts::default());
    let mut j = 0;
    for w in 0..12 {
        let part = panel.join(format!("windows/w{w:02}.bin"));
        for (l, c, p) in read_blocks_raw(&part, None) {
            if is_open[j] {
                let dst = if train.blocks < 117 {
                    &mut train
                } else {
                    &mut held
                };
                dst.add(&build_block_input(&l, &c, p), &order);
            }
            j += 1;
        }
    }
    assert_eq!((j, train.blocks, held.blocks), (431, 117, 116));
    train.record("train");
    assert_eq!(held.record("held"), [13525480, 7788284, 7415291]);
    for (key, count, packed, strict) in [
        ("c00", 21804097, 12100838, 18670841),
        ("c07", 20709531, 11337953, 18115867),
    ] {
        let mut z = Counts::default();
        let part = panel.join(format!("distinct/{key}.bin"));
        for (l, c, p) in read_blocks_raw(&part, Some(300)) {
            if !is_open_shaped(&l) {
                continue;
            }
            z.add(&build_block_input(&l, &c, p), &order);
            if z.blocks == 100 {
                let [m, _, actual] = z.record(&format!("{key}-100"));
                assert_eq!((m, actual), (count, packed));
            }
            if z.blocks == 150 {
                break;
            }
        }
        assert_eq!(z.blocks, 150);
        assert_eq!(z.record(&format!("{key}-150"))[1], strict);
    }
}
