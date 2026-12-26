// The census export is separate from both the simulation and the whole decoder.
use std::cell::Cell;
thread_local! {
    static OBS: Cell<Option<(crate::open::Counts, usize, usize, usize)>> = const { Cell::new(None) };
    static SUCCESS: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn observe(
    r: &runs::ranks::Ranks,
    stats: Option<crate::open::Counts>,
    edges: usize,
    bands: usize,
) {
    let mut counts = stats.unwrap_or_default();
    counts.n = r.n;
    counts.thick = r.strips.len() / 3;
    counts.retained = r.m as usize;
    OBS.with(|x| assert!(x.replace(Some((counts, r.strips.capacity(), edges, bands))).is_none()));
    if let Some(dir) = std::env::var_os("STRIP_TRACE") {
        let mut bytes = Vec::new();
        for &w in [r.n as u32, r.m, r.mark, counts.thick as u32]
            .iter()
            .chain(&r.thin.0)
            .chain(&r.thick.0)
            .chain(&r.rows.0)
            .chain(&r.strips)
        {
            bytes.extend(w.to_le_bytes());
        }
        use std::io::Write;
        std::fs::OpenOptions::new().create(true).append(true).open(dir)
            .unwrap().write_all(&bytes).unwrap();
    }
}

fn report(i: usize, out: usize, accepted: bool) {
    if i == 0 {
        println!("block\tout\tattempt\tcaptured\tprogram\tn\tm\tstrips\tnodes\tsteps\tbands\tspirals\tstrip_cap\tedge_cap\tband_cap");
    }
    let row = OBS.with(Cell::take);
    let attempt = row.is_some() as u8;
    let (s, strips, edges, bands) = row.unwrap_or_default();
    let success = SUCCESS.with(Cell::take) as u8;
    let program = u8::from(accepted);
    println!("{i}\t{out}\t{attempt}\t{success}\t{program}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{strips}\t{edges}\t{bands}",
        s.n, s.retained, s.thick, s.open_nodes, s.steps, s.bands, s.spirals as u8);
}
