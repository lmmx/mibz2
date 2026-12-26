//! Audit publication and return order without observing time.
#![forbid(unsafe_code)]
use super::{Buffer, Plan, MAX_WORKERS};
use crate::open::Program;
use std::io::Write;

#[derive(Default, Clone)]
struct Row {
    sizes: [(usize, usize); 4],
    result: Option<([usize; 6], Plan, &'static str)>,
}

impl Row {
    fn see(&mut self, step: usize, buf: &Buffer) {
        self.sizes[step] = (buf.pre.len(), buf.pre.capacity());
    }
}

pub(super) struct Trace {
    events: Vec<(u8, usize, usize)>,
    rows: Vec<Row>,
    finishing: [Option<usize>; MAX_WORKERS],
    pub(super) epochs: Vec<(usize, usize)>,
}

impl Trace {
    pub(super) fn new(count: usize) -> Self {
        Self {
            events: Vec::with_capacity(4 * count),
            rows: vec![Row::default(); count],
            finishing: [None; MAX_WORKERS],
            epochs: Vec::new(),
        }
    }

    pub(super) fn epoch(&mut self, width: usize) {
        assert!(self.finishing.iter().all(Option::is_none));
        self.epochs.push((self.events.len(), width));
    }

    pub(super) fn assign(&mut self, slot: usize, i: usize, buf: &Buffer) {
        self.rows[i].see(0, buf);
        self.events.push((0, slot, i));
    }

    pub(super) fn publish(&mut self, slot: usize, i: usize, buf: &Buffer, p: Plan) {
        let live = buf.program.as_ref().is_some_and(|x| x.len != 0);
        let route = if live {
            assert_eq!(p.len, buf.program.as_ref().unwrap().len);
            assert!(buf.settled_crc.is_none());
            "program"
        } else if buf.settled_crc.is_some() {
            "settled"
        } else if buf.runs.is_empty() {
            "literal"
        } else {
            "runs"
        };
        let row = &mut self.rows[i];
        row.see(1, buf);
        let payload = (Program::scratch_event(live), p, route);
        assert!(row.result.replace(payload).is_none());
        self.events.push((1, slot, i));
    }

    pub(super) fn claim(&mut self, slot: usize, i: usize, buf: &Buffer) {
        assert!(self.finishing[slot].replace(i).is_none());
        self.rows[i].see(2, buf);
        self.events.push((2, slot, i));
    }

    pub(super) fn release(&mut self, slot: usize, buf: &Buffer) {
        let i = self.finishing[slot].take().unwrap();
        self.rows[i].see(3, buf);
        self.events.push((3, slot, i));
    }

    pub(super) fn dump(&self, bits: &[u64]) {
        assert_eq!(bits.len(), self.rows.len());
        assert_eq!(self.events.len(), 4 * self.rows.len());
        assert!(self.finishing.iter().all(Option::is_none));
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for (cut, workers) in &self.epochs {
            writeln!(out, "epoch {cut} {workers}").unwrap();
        }
        for (step, slot, i) in self.events.iter().copied() {
            let row = &self.rows[i];
            let (len, cap) = row.sizes[step as usize];
            write!(out, "{step} {slot} {i} {len} {cap}").unwrap();
            if step == 1 {
                let (fields, p, route) = row.result.unwrap();
                write!(
                    out,
                    " {} {} {} {:08x} {} {route}",
                    bits[i], p.end, p.level, p.crc, p.len
                )
                .unwrap();
                for x in fields {
                    write!(out, " {x}").unwrap();
                }
            }
            writeln!(out).unwrap();
        }
        out.flush().unwrap();
    }
}
