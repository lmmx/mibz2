fn main() {
    for str_path in std::env::args().skip(1) {
        let data = std::fs::read(&str_path).unwrap();
        let name = std::path::Path::new(&str_path)
            .file_name()
            .unwrap()
            .to_str()
            .unwrap();
        let mut scanner = stream::Scanner::new(stream::SliceSource(&data));
        let mut n = 0usize;
        while let stream::CompactEvent::Block { symbols, .. } =
            scanner.next_compact(Default::default()).unwrap()
        {
            let sample = symbols
                .syms
                .bytes
                .iter()
                .take(256)
                .filter(|&&x| x >= 33)
                .count();
            let all = symbols.syms.bytes.iter().filter(|&&x| x >= 33).count();
            println!(
                "{} {} {} {} {} {} {}",
                name,
                n,
                symbols.syms.bytes.len(),
                sample,
                all,
                symbols.syms.pos256.len(),
                runs::takes_runs_compact(&symbols) as u8
            );
            n += 1;
        }
    }
}
