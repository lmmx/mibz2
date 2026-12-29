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
        use std::io::{BufRead, Write};
        if let Some((ctl, ack)) = self.0.as_mut() {
            writeln!(ctl, "{command}").unwrap();
            ctl.flush().unwrap();
            let mut line = String::new();
            ack.read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "ack");
        }
    }
}
