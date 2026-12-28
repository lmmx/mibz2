// stdin: primary, limit, L as decimal bytes. Feed singleton records to exercise maximal.
include!("selection.rs");
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let mut fields = line.split_whitespace().map(|n| n.parse::<u32>().unwrap());
        let p = fields.next().unwrap();
        let limit = fields.next().unwrap();
        let records = fields.map(|c| ((c as u16) << 8) | 1).collect::<Vec<_>>();
        let mut keep = vec![];
        each_run(&records, p, limit, |_, x, width, retain| {
            if retain {
                keep.extend(x..x + width);
            }
        });
        println!("{}", keep.iter().map(u32::to_string).collect::<Vec<_>>().join(" "));
    }
}
