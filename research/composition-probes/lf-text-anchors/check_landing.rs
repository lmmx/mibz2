use super::landing::*;
use super::*;
pub fn bench() {
    println!("id\tn\tm\tentries\tqueries\tquartets\tflags\tdense\tedits\tplan_bytes\tbase_ns\tbuild_ns\tquery_ns\tjoin_ns\twrite_ns\tcrc_ns\tbytes");
    corpus::blocks(|b| {
        let k = mibz2::Kernels::detect();
        let t = Instant::now();
        let r = Runs::new(&b.rec, b.n);
        let base = t.elapsed().as_nanos();
        let t = Instant::now();
        let a = Jump::<32>::make(&r);
        let build = t.elapsed().as_nanos();
        let t = Instant::now();
        let ids = a.sample(b.p, b.n);
        let query = t.elapsed().as_nanos();
        let t = Instant::now();
        let plan = Plan::make(&r, &a, &ids, b.n).unwrap();
        let join = t.elapsed().as_nanos();
        let t = Instant::now();
        let mut dst = vec![0; plan.bytes];
        plan.write(&a.words, &ids, &mut dst);
        let write = t.elapsed().as_nanos();
        let t = Instant::now();
        let crc = mibz2::crc::crc32(&dst, k);
        let check = t.elapsed().as_nanos();
        assert!(dst == b.out && b.crc == crc);
        assert_eq!(a.write(&ids, b.n), b.pre);
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            b.id,
            b.n,
            b.m,
            a.births,
            ids.len(),
            plan.quartets,
            plan.flagged,
            plan.dense as u8,
            plan.changes(),
            plan.memory(),
            base,
            build,
            query,
            join,
            write,
            check,
            dst.len()
        );
    });
}
