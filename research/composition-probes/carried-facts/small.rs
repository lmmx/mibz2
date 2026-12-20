mod count;
use std::io::BufRead;
fn main() {
    for line in std::io::stdin().lock().lines() {
        let v = line
            .unwrap()
            .split_whitespace()
            .map(|x| x.parse::<usize>().unwrap())
            .collect::<Vec<_>>();
        let fields = count::counts(v[0], &v[1..]);
        println!(
            "{}",
            fields
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join("\t")
        );
    }
}
