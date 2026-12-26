//! Pass each scanner one borrowed first-epoch assignment, or close its
//! receiver. Nothing here runs inside a block or outlives this call.
#![forbid(unsafe_code)]

use super::*;
use std::sync::mpsc::{sync_channel, SyncSender};

struct Assignment<'team, 'out> {
    pool: &'team Pool<'out>,
    data: &'team [u8],
    bits: &'team [u64],
    levels: &'team [u32],
    k: Kernels,
    decoder: &'team mut Decoder,
}

impl Assignment<'_, '_> {
    fn run(self) {
        self.pool
            .run(self.data, self.bits, self.levels, self.k, self.decoder);
    }
}

pub(super) struct Team<'team, 'out> {
    assignments: Vec<SyncSender<Assignment<'team, 'out>>>,
}

impl<'team, 'out> Team<'team, 'out> {
    pub(super) fn run(
        mut self,
        pool: &'team Pool<'out>,
        decode: &'team mut Decode<'_>,
    ) -> Option<()> {
        let (primary, others) = decode.decoders.split_first_mut()?;
        if others.len() > self.assignments.len() {
            return None;
        }
        // A narrower budget releases the excess scanners without scratch.
        self.assignments.truncate(others.len());
        let assign = |decoder| Assignment {
            pool,
            data: decode.data,
            bits: decode.bits,
            levels: &decode.levels,
            k: decode.k,
            decoder,
        };
        for (tx, decoder) in self.assignments.into_iter().zip(others) {
            if tx.send(assign(decoder)).is_err() {
                pool.cancel();
                return None;
            }
        }
        assign(primary).run();
        Some(())
    }
}

/// The caller owns all the assignment senders. An exit before publication
/// drops them, releasing every scanner before the enclosing scope joins.
/// A scan cannot wait for work while holding a live report sender.
pub(super) fn launch<'team, 'out: 'team, R>(
    data: &[u8],
    workers: usize,
    setup: impl FnOnce(Vec<u64>, Team<'team, 'out>) -> Option<R>,
) -> Option<R> {
    let scan = stripes(data, workers)?;
    std::thread::scope(|scope| {
        let mut assignments = Vec::with_capacity(workers - 1);
        if workers == 1 {
            return setup(scan(0)?, Team { assignments });
        }
        let (done, reports) = sync_channel(workers - 1);
        for i in 1..workers {
            let report = done.clone();
            let (assign, jobs) = sync_channel::<Assignment<'team, 'out>>(1);
            std::thread::Builder::new()
                .spawn_scoped(scope, move || {
                    let part = catch_unwind(AssertUnwindSafe(|| scan(i))).ok().flatten();
                    if report.send((i, part)).is_err() {
                        return;
                    }
                    drop(report);
                    if let Ok(job) = jobs.recv() {
                        job.run();
                    }
                })
                .ok()?;
            assignments.push(assign);
        }
        drop(done);
        let mut bits = scan(0)?;
        let mut parts = vec![None; workers - 1];
        for _ in 1..workers {
            let (i, part) = reports.recv().ok()?;
            parts[i - 1] = Some(part?);
        }
        for part in parts {
            let part = part?;
            if bits.len() + part.len() > MAX_BLOCKS {
                return None;
            }
            bits.extend(part);
        }
        setup(bits, Team { assignments })
    })
}
