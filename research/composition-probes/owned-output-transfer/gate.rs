// Matched perf stat control and acknowledgement FIFOs, as in
// ten-worker-memory-traffic. No perf on local screens or wall samples.
struct Gate(Option<(fs::File, std::io::BufReader<fs::File>)>);
impl Gate {
    fn new() -> Self {
        Self(env::var_os("TRANSFER_PERF").map(|dir| {
            let dir = std::path::PathBuf::from(dir);
            let ctl = fs::OpenOptions::new()
                .write(true)
                .open(dir.join("ctl"))
                .unwrap();
            let ack = fs::File::open(dir.join("ack")).unwrap();
            (ctl, std::io::BufReader::new(ack))
        }))
    }
    fn command(&mut self, command: &str) {
        use std::io::Write;
        if let Some((ctl, ack)) = self.0.as_mut() {
            writeln!(ctl, "{command}").unwrap();
            ctl.flush().unwrap();
            // perf versions may NUL-terminate a reply. Consume exactly
            // one token, allowing delimiters after the preceding reply.
            let mut byte = [0; 1];
            loop {
                ack.read_exact(&mut byte).unwrap();
                if !matches!(byte[0], 0 | b'\n' | b'\r') {
                    break;
                }
            }
            let mut rest = [0; 2];
            ack.read_exact(&mut rest).unwrap();
            assert_eq!([byte[0], rest[0], rest[1]], *b"ack");
        }
    }
}
