//! Sequential observer in staged test trees only. Never supplies a graph.
#![forbid(unsafe_code)]
use std::cell::Cell;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) enum Trial {
    #[default]
    Ordinary,
    Wired,
    Taped,
    Deep,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(crate) struct Trace {
    pub(crate) rank_entries: u8,
    pub(crate) rank_graph: u8,
    pub(crate) rank_record: u8,
    pub(crate) budget: usize,
    pub(crate) need: usize,
    pub(crate) short: bool,
    pub(crate) run_entries: u8,
    pub(crate) run_record: u8,
    pub(crate) vetoes: u8,
}

#[derive(Default, Clone, Copy)]
struct State {
    trace: Trace,
    trial: Trial,
    ranks: bool,
}

thread_local! {
    static ROW: Cell<Option<State>> = const { Cell::new(None) };
}

fn update<R>(f: impl FnOnce(&mut State) -> R) -> R {
    ROW.with(|cell| {
        let mut state = cell.take().expect("outside a measured plan");
        let result = f(&mut state);
        cell.set(Some(state));
        result
    })
}

pub(crate) fn start(trial: Trial) {
    ROW.with(|cell| {
        assert!(cell
            .replace(Some(State {
                trial,
                ..State::default()
            }))
            .is_none());
    });
}

// These are the actual switches and the caller's still-live reusable program.
// Nothing here resets their values.
fn check(enabled: bool, len: usize) {
    assert!(!enabled, "metadata still enabled");
    assert_eq!(len, 0, "program still published");
}

pub(super) fn enter_ranks(enabled: bool, len: usize) {
    check(enabled, len);
    update(|s| {
        assert_eq!(s.trace, Trace::default());
        s.trace.rank_entries = 1;
        s.ranks = true;
    });
}

pub(super) fn enter_runs(enabled: bool, len: usize) -> bool {
    check(enabled, len);
    update(|s| {
        assert_eq!(s.trace.run_entries, 0);
        s.trace.run_entries = 1;
        s.ranks = false;
        let refuse = s.trial == Trial::Deep;
        s.trace.vetoes += u8::from(refuse);
        refuse
    })
}

pub(super) fn wired(enabled: bool, len: usize) -> bool {
    check(enabled, len);
    update(|s| {
        assert!(s.ranks);
        assert_eq!(s.trace.rank_graph, 0);
        s.trace.rank_graph = 1;
        let refuse = s.trial == Trial::Wired;
        s.trace.vetoes += u8::from(refuse);
        refuse
    })
}

pub(super) fn page_check(enabled: bool, len: usize, budget: usize, need: usize, other_ok: bool) {
    check(enabled, len);
    update(|s| {
        if s.ranks {
            assert_eq!(s.trace.rank_graph, 1);
            assert_eq!(s.trace.need, 0);
            s.trace.need = need;
            s.trace.budget = budget;
            s.trace.short = other_ok && need > budget;
        } else {
            assert_eq!(s.trace.run_entries, 1);
        }
    });
}

pub(super) fn taped(enabled: bool, len: usize) -> bool {
    check(enabled, len);
    update(|s| {
        if s.ranks {
            assert_eq!(s.trace.rank_graph, 1);
            assert_eq!(s.trace.rank_record, 0);
            assert!(s.trace.need > 0 && s.trace.need <= s.trace.budget);
            s.trace.rank_record = 1;
            let refuse = matches!(s.trial, Trial::Taped | Trial::Deep);
            s.trace.vetoes += u8::from(refuse);
            refuse
        } else {
            assert_eq!(s.trace.run_entries, 1);
            assert_eq!(s.trace.run_record, 0);
            s.trace.run_record = 1;
            false
        }
    })
}

pub(crate) fn finish(graphs: usize, program: bool) -> Trace {
    let s = ROW.with(Cell::take).unwrap();
    let t = s.trace;
    assert_eq!(usize::from(t.rank_graph), graphs);
    assert!(t.rank_record <= t.rank_graph && t.rank_graph <= t.rank_entries);
    assert!(t.run_record <= t.run_entries);
    if t.short {
        assert_eq!((t.rank_graph, t.rank_record, t.run_entries), (1, 0, 1));
    }
    match s.trial {
        Trial::Ordinary => {
            assert_eq!(t.vetoes, 0);
            if t.rank_record != 0 {
                assert_eq!(t.run_entries, 0);
            }
            assert_eq!(program, t.rank_record + t.run_record == 1);
        }
        Trial::Wired | Trial::Taped | Trial::Deep => {
            let deep = s.trial == Trial::Deep;
            assert_eq!((t.rank_entries, t.rank_graph, t.run_entries), (1, 1, 1));
            assert_eq!(t.rank_record, u8::from(s.trial != Trial::Wired));
            assert_eq!(t.vetoes, 1 + u8::from(deep));
            assert_eq!(program, t.run_record == 1);
            assert!(!deep || !program);
        }
    }
    t
}
