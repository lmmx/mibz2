//! Stage A1 (census across all four `ff <= 1` policies) and Stage A2 (prebuilt consumer timing)
//! for `derived-move-warm-gap`.

use super::*;

pub(crate) fn run() {
    let args: Vec<String> = std::env::args().collect();
    let mut wikidata_path = String::new();
    let mut repeats = 7usize;
    let mut build_tag = "baseline".to_string();
    let mut raw_out_path = String::new();
    let mut census_out_path = String::new();
    let mut census_only = false;

    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--wikidata" => {
                i += 1;
                wikidata_path = args[i].clone();
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse().expect("repeats");
            }
            "--build-tag" => {
                i += 1;
                build_tag = args[i].clone();
            }
            "--raw-out" => {
                i += 1;
                raw_out_path = args[i].clone();
            }
            "--census-out" => {
                i += 1;
                census_out_path = args[i].clone();
            }
            "--census-only" => {
                census_only = true;
            }
            other => panic!("unknown arg: {other}"),
        }
        i += 1;
    }

    run_synthetic_exactness();
    run_random_bijection_stress();

    if wikidata_path.is_empty() {
        return;
    }

    let blocks = load_wikidata_heldout(&wikidata_path);
    let n_tot: usize = blocks.iter().map(|b| b.n).sum();

    let mut packed_items = Vec::with_capacity(blocks.len());
    let mut sel_rle_u8_items = Vec::with_capacity(blocks.len());
    let mut p64_items: Vec<MoveD1P64> = Vec::with_capacity(blocks.len());
    let mut p64src_items: Vec<MoveD1P64> = Vec::with_capacity(blocks.len());
    let mut p64_ok = true;

    let mut pol_b_tot = [0u64; 4];
    let mut pol_b_max = [0usize; 4];
    let mut pol_splits = [0u64; 4];
    let mut pol_pops = [0u64; 4];
    let mut pol_zcasc = [0u64; 4];
    let mut pol_ff = [[0u64; 2]; 4];
    let mut pol_ok = [true; 4];
    let mut pol_bytes = [0usize; 4];
    let mut pol_models: [Vec<MoveFf1>; 4] = [
        Vec::with_capacity(blocks.len()),
        Vec::with_capacity(blocks.len()),
        Vec::with_capacity(blocks.len()),
        Vec::with_capacity(blocks.len()),
    ];

    let mut census_lines = vec![
        "block\tk\tsigma\tr_D\tB_d1\tB_p64\tB_ff1_left\tsplits_left\tB_ff1_minc\tsplits_minc\tB_ff1_slack\tsplits_slack\tzcasc_slack\tB_ff1_d1slack\tsplits_d1slack\tzcasc_d1slack\tpacked_B".to_string()
    ];

    let mut tot_k = 0u64;
    let mut tot_runs = 0u64;
    let mut tot_b_d1 = 0u64;
    let mut tot_b_p64 = 0u64;

    for (bi, b) in blocks.iter().enumerate() {
        let mask_top3 = build_interval_mask(b.geom.top1_3gram, b.n, b.orig_ptr);
        let fixture = FlatSpanMap::from_mask(&b.geom, b.n, b.orig_ptr, &mask_top3, INLINE32);
        let dm = DerivedModel::build(&b.geom, b.n, b.orig_ptr, &fixture);
        dm.verify_against_fixture(&fixture);

        let sel_rle_u8 = DerivedSelectRleU8::build(&dm, &fixture);
        let base = base_bands_pub(&dm);
        let (_, st_d1_bit) =
            balance_d1_bitset(base.clone(), dm.k, None).expect("d1 bitset terminates");
        let p64 = MoveD1P64::build(&dm, &fixture);
        let p64src = MoveD1P64::build(&dm, &fixture);
        if let Some(m) = &p64 {
            let (_, st_p64_bit) = balance_d1_bitset(base, dm.k, Some(P64_LEN1_CAP))
                .expect("d1 cap_len1 bitset terminates");
            assert_eq!(
                st_p64_bit.b_bal, m.stats.b_bal,
                "block {bi}: bitset vs BTreeMap p64 band count mismatch"
            );
            tot_b_p64 += m.stats.b_bal as u64;
        }
        tot_k += dm.k as u64;
        tot_runs += dm.runs_l_d as u64;
        tot_b_d1 += st_d1_bit.b_bal as u64;

        let mut row_b = [String::new(), String::new(), String::new(), String::new()];
        let mut row_sp = [String::new(), String::new(), String::new(), String::new()];
        let mut row_zc = [String::new(), String::new(), String::new(), String::new()];
        for (pi, &pol) in Ff1Policy::ALL.iter().enumerate() {
            match MoveFf1::build(&dm, &fixture, pol) {
                Some(m) => {
                    pol_b_tot[pi] += m.stats.b_bal as u64;
                    pol_b_max[pi] = pol_b_max[pi].max(m.stats.b_bal);
                    pol_splits[pi] += m.stats.splits as u64;
                    pol_pops[pi] += m.stats.pops as u64;
                    pol_zcasc[pi] += m.stats.zero_cascade_splits as u64;
                    pol_bytes[pi] += m.breakdown.total();
                    let h = m.ff_histogram();
                    pol_ff[pi][0] += h[0];
                    pol_ff[pi][1] += h[1];
                    row_b[pi] = m.stats.b_bal.to_string();
                    row_sp[pi] = m.stats.splits.to_string();
                    row_zc[pi] = m.stats.zero_cascade_splits.to_string();
                    pol_models[pi].push(m);
                }
                None => {
                    pol_ok[pi] = false;
                    row_b[pi] = "NC".into();
                    row_sp[pi] = "NC".into();
                    row_zc[pi] = "NC".into();
                }
            }
        }

        let pb_str = p64
            .as_ref()
            .map_or_else(|| "NC".to_string(), |m| m.stats.b_bal.to_string());
        census_lines.push(format!(
            "{bi}\t{}\t{}\t{}\t{}\t{pb_str}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            dm.k,
            dm.sigma,
            dm.runs_l_d,
            st_d1_bit.b_bal,
            row_b[0],
            row_sp[0],
            row_b[1],
            row_sp[1],
            row_b[2],
            row_sp[2],
            row_zc[2],
            row_b[3],
            row_sp[3],
            row_zc[3],
            fixture.struct_bytes(),
        ));

        packed_items.push(fixture);
        sel_rle_u8_items.push(sel_rle_u8);
        match (p64, p64src) {
            (Some(m), Some(ms)) => {
                p64_items.push(m);
                p64src_items.push(ms);
            }
            _ => p64_ok = false,
        }
    }

    if !census_out_path.is_empty() {
        std::fs::write(&census_out_path, census_lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {census_out_path}: {e}"));
    }

    let packed_struct: usize = packed_items.iter().map(FlatSpanMap::struct_bytes).sum();
    let packed_dict: usize = packed_items.iter().map(FlatSpanMap::dict_bytes).sum();
    let packed_visits: u64 = packed_items.iter().map(|x| x.visits).sum();

    eprintln!(
        "[stage-a1] 116 held-out blocks: k={tot_k}, r_D={tot_runs}, B_d1={tot_b_d1} ({:.4}x r_D), B_p64={tot_b_p64} ({:.4}x r_D), packed_B={packed_struct}, 0.75x_gate={}",
        tot_b_d1 as f64 / tot_runs as f64,
        tot_b_p64 as f64 / tot_runs as f64,
        (packed_struct * 3) / 4,
    );
    eprintln!(
        "[stage-a1] {:18} {:>10} {:>8} {:>8} {:>10} {:>8} {:>10} {:>10} {:>8} {:>14}",
        "policy",
        "B_ff1",
        "B/r_D",
        "B_max",
        "routing_B",
        "x_pack",
        "splits",
        "pops",
        "zcasc%",
        "walk_ff0/ff1"
    );
    let mut best_pi: Option<usize> = None;
    for (pi, &pol) in Ff1Policy::ALL.iter().enumerate() {
        if pol_ok[pi] {
            let ff_sum = (pol_ff[pi][0] + pol_ff[pi][1]).max(1);
            let zc_pct = if pol_splits[pi] > 0 {
                100.0 * pol_zcasc[pi] as f64 / pol_splits[pi] as f64
            } else {
                0.0
            };
            eprintln!(
                "[stage-a1] {:18} {:>10} {:>7.4}x {:>8} {:>10} {:>7.4}x {:>10} {:>10} {:>7.2}% {:>6.2}%/{:.2}%",
                pol.name(),
                pol_b_tot[pi],
                pol_b_tot[pi] as f64 / tot_runs as f64,
                pol_b_max[pi],
                pol_bytes[pi],
                pol_bytes[pi] as f64 / packed_struct as f64,
                pol_splits[pi],
                pol_pops[pi],
                zc_pct,
                100.0 * pol_ff[pi][0] as f64 / ff_sum as f64,
                100.0 * pol_ff[pi][1] as f64 / ff_sum as f64,
            );
            if best_pi.is_none_or(|cur| pol_b_tot[pi] < pol_b_tot[cur]) {
                best_pi = Some(pi);
            }
        } else {
            eprintln!("[stage-a1] {:18} NOT CONSTRUCTIBLE", pol.name());
        }
    }

    if census_only {
        let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
        let mut out = Vec::with_capacity(max_n + INLINE32);
        let mut checked = 0usize;
        for (pi, &pol) in Ff1Policy::ALL.iter().enumerate() {
            if !pol_ok[pi] {
                continue;
            }
            for (bi, b) in blocks.iter().enumerate() {
                out.clear();
                out.resize(b.n + INLINE32, 0xA5);
                consume_move_ff1_src(&pol_models[pi][bi], &mut out);
                assert_eq!(out, b.expected, "ff1 {:?} mismatch block {bi}", pol);
                checked += 1;
            }
        }
        eprintln!("[stage-a1] census-only decode exactness: {checked}/{checked} PASS");
        return;
    }

    let best_idx = best_pi.expect("at least one ff<=1 policy constructible");
    eprintln!(
        "[stage-a2] selected smallest-B ff<=1 policy: {} (B={}, {:.4}x r_D, routing_B={} = {:.4}x packed)",
        Ff1Policy::ALL[best_idx].name(),
        pol_b_tot[best_idx],
        pol_b_tot[best_idx] as f64 / tot_runs as f64,
        pol_bytes[best_idx],
        pol_bytes[best_idx] as f64 / packed_struct as f64,
    );

    let sum_bd = |iter: Box<dyn Iterator<Item = RoutingBreakdown> + '_>| -> RoutingBreakdown {
        let mut tot = RoutingBreakdown::default();
        for x in iter {
            tot.add(x);
        }
        tot
    };

    let sel_rle_u8_bd = sum_bd(Box::new(sel_rle_u8_items.iter().map(|x| x.breakdown)));
    let p64_bd = sum_bd(Box::new(p64_items.iter().map(|x| x.breakdown)));

    let ff1_dst_items = std::mem::take(&mut pol_models[best_idx]);
    let ff1_bd = sum_bd(Box::new(ff1_dst_items.iter().map(|x| x.breakdown)));
    let mut ff1_src_items = Vec::with_capacity(ff1_dst_items.len());
    let mut ff1_struct_items = Vec::with_capacity(ff1_dst_items.len());
    for m in &ff1_dst_items {
        ff1_src_items.push(MoveFf1 {
            n: m.n,
            k: m.k,
            rule: m.rule,
            x0: m.x0,
            rec_dst: Vec::new(),
            rec_src: m.rec_src.clone(),
            entries_src: Vec::new(),
            spans: m.spans.clone(),
            spelling: m.spelling.clone(),
            breakdown: m.breakdown,
            stats: m.stats,
        });
        ff1_struct_items.push(MoveFf1 {
            n: m.n,
            k: m.k,
            rule: m.rule,
            x0: m.x0,
            rec_dst: Vec::new(),
            rec_src: Vec::new(),
            entries_src: m.entries_src.clone(),
            spans: m.spans.clone(),
            spelling: m.spelling.clone(),
            breakdown: m.breakdown,
            stats: m.stats,
        });
    }

    let mut arms = vec![
        ArmBundle {
            name: "packed_edges",
            routing_bytes: packed_struct,
            dict_bytes: packed_dict,
            breakdown: RoutingBreakdown::default(),
            visits: packed_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::PackedEdges(packed_items),
        },
        ArmBundle {
            name: "derived_select_rle_u8",
            routing_bytes: sel_rle_u8_bd.total(),
            dict_bytes: packed_dict,
            breakdown: sel_rle_u8_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 2.0,
            data: ArmData::DerivedSelectRleU8(sel_rle_u8_items),
        },
    ];
    if p64_ok {
        arms.push(ArmBundle {
            name: "move_d1_p64",
            routing_bytes: p64_bd.total(),
            dict_bytes: packed_dict,
            breakdown: p64_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::MoveP64(p64_items),
        });
        arms.push(ArmBundle {
            name: "move_d1_p64src",
            routing_bytes: p64_bd.total(),
            dict_bytes: packed_dict,
            breakdown: p64_bd,
            visits: packed_visits,
            dep_loads_per_anchor: 1.0,
            data: ArmData::MoveP64Src(p64src_items),
        });
    }
    arms.push(ArmBundle {
        name: "move_ff1_dst",
        routing_bytes: ff1_bd.total(),
        dict_bytes: packed_dict,
        breakdown: ff1_bd,
        visits: packed_visits,
        dep_loads_per_anchor: 1.0,
        data: ArmData::MoveFf1Dst(ff1_dst_items),
    });
    arms.push(ArmBundle {
        name: "move_ff1_src",
        routing_bytes: ff1_bd.total(),
        dict_bytes: packed_dict,
        breakdown: ff1_bd,
        visits: packed_visits,
        dep_loads_per_anchor: 1.0,
        data: ArmData::MoveFf1Src(ff1_src_items),
    });
    arms.push(ArmBundle {
        name: "move_ff1_struct_src",
        routing_bytes: ff1_bd.total(),
        dict_bytes: packed_dict,
        breakdown: ff1_bd,
        visits: packed_visits,
        dep_loads_per_anchor: 1.0,
        data: ArmData::MoveFf1StructSrc(ff1_struct_items),
    });

    let max_n = blocks.iter().map(|b| b.n).max().unwrap_or(0);
    let mut out = Vec::with_capacity(max_n + INLINE32);
    let mut checked = 0usize;
    for arm in &arms {
        for (bi, b) in blocks.iter().enumerate() {
            out.clear();
            out.resize(b.n + INLINE32, 0xA5);
            arm.consume_one(bi, &mut out);
            assert_eq!(
                out, b.expected,
                "wikidata decode mismatch arm={} block={bi}",
                arm.name
            );
            checked += 1;
        }
    }
    eprintln!(
        "[wikidata] full decode exactness: {checked}/{checked} PASS (116 blocks x {} arms)",
        arms.len()
    );

    let mut flush_buf = vec![0u8; COLD_FLUSH_BYTES];
    let mut warm_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut cold_samples = vec![vec![0.0f64; repeats]; arms.len()];
    let mut raw_lines = vec!["build\tmode\trepeat\tarm\tms".to_string()];

    eprintln!(
        "[wikidata] start timing (build={build_tag}, {} arms, 116 blocks, {n_tot} B, {repeats} repeats), loadavg: {}",
        arms.len(),
        read_loadavg()
    );

    for r in 0..repeats {
        let order: Vec<usize> = if r % 2 == 0 {
            (0..arms.len()).collect()
        } else {
            (0..arms.len()).rev().collect()
        };
        for &idx in &order {
            let w = measure_warm_pass(&arms[idx], &mut out);
            warm_samples[idx][r] = w;
            raw_lines.push(format!(
                "{build_tag}\twarm\t{}\t{}\t{w:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        for &idx in &order {
            let c = measure_cold_pass(&arms[idx], &mut out, &mut flush_buf);
            cold_samples[idx][r] = c;
            raw_lines.push(format!(
                "{build_tag}\tcold\t{}\t{}\t{c:.4}",
                r + 1,
                arms[idx].name
            ));
        }
        eprintln!(
            "[wikidata] repeat {}/{repeats} done, loadavg: {}",
            r + 1,
            read_loadavg()
        );
    }

    if !raw_out_path.is_empty() {
        std::fs::write(&raw_out_path, raw_lines.join("\n") + "\n")
            .unwrap_or_else(|e| panic!("write {raw_out_path}: {e}"));
    }

    let (pw_med, pw_min, pw_max) = median_min_max(&warm_samples[0]);
    let (pc_med, pc_min, pc_max) = median_min_max(&cold_samples[0]);
    let warm_spread = pw_max / pw_min;
    let cold_spread = pc_max / pc_min;
    let warm_valid = warm_spread <= 1.25;
    let cold_valid = cold_spread <= 1.25;
    eprintln!(
        "[wikidata] validity (packed_edges): warm_spread={warm_spread:.4} ({pw_min:.3}..{pw_max:.3}, valid={warm_valid}), cold_spread={cold_spread:.4} ({pc_min:.3}..{pc_max:.3}, valid={cold_valid})"
    );

    println!(
        "build\tarm\tvisits\trouting_B\trouting_ratio\tcode_B\tsupport_B\texc_meta_B\tcode_bpa\tdict_B\tfull_B\tdep_loads\twarm_med_ms\twarm_min_ms\twarm_max_ms\twarm_ratio\twarm_valid\tcold_med_ms\tcold_min_ms\tcold_max_ms\tcold_ratio\tcold_valid\twarm_vs_p64\tcold_vs_p64\twarm_paired_vs_packed\tcold_paired_vs_packed\twarm_paired_vs_p64\tcold_paired_vs_p64"
    );
    let p64_arm_idx = arms
        .iter()
        .position(|a| a.name == "move_d1_p64")
        .unwrap_or(0);
    let (p64w_med, _, _) = median_min_max(&warm_samples[p64_arm_idx]);
    let (p64c_med, _, _) = median_min_max(&cold_samples[p64_arm_idx]);
    let paired = |a: &[f64], b: &[f64]| -> f64 {
        let r: Vec<f64> = a.iter().zip(b).map(|(x, y)| x / y).collect();
        median_min_max(&r).0
    };

    for (idx, arm) in arms.iter().enumerate() {
        let (wm, wmin, wmax) = median_min_max(&warm_samples[idx]);
        let (cm, cmin, cmax) = median_min_max(&cold_samples[idx]);
        let routing_ratio = arm.routing_bytes as f64 / packed_struct as f64;
        let code_bpa = (arm.breakdown.code_bytes as f64 * 8.0) / tot_k as f64;
        println!(
            "{}\t{}\t{}\t{}\t{:.4}\t{}\t{}\t{}\t{:.2}\t{}\t{}\t{:.2}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{}\t{:.3}\t{:.3}\t{:.3}\t{:.4}\t{}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}\t{:.4}",
            build_tag,
            arm.name,
            arm.visits,
            arm.routing_bytes,
            routing_ratio,
            arm.breakdown.code_bytes,
            arm.breakdown.support_bytes,
            arm.breakdown.exception_meta_bytes,
            code_bpa,
            arm.dict_bytes,
            arm.routing_bytes + arm.dict_bytes,
            arm.dep_loads_per_anchor,
            wm,
            wmin,
            wmax,
            wm / pw_med,
            if warm_valid { "VALID" } else { "VOID" },
            cm,
            cmin,
            cmax,
            cm / pc_med,
            if cold_valid { "VALID" } else { "VOID" },
            wm / p64w_med,
            cm / p64c_med,
            paired(&warm_samples[idx], &warm_samples[0]),
            paired(&cold_samples[idx], &cold_samples[0]),
            paired(&warm_samples[idx], &warm_samples[p64_arm_idx]),
            paired(&cold_samples[idx], &cold_samples[p64_arm_idx]),
        );
    }
}
