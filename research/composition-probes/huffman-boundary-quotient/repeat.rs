    for _ in 1..4 {
        syms.clear();
        let trial=decode_runs(
            &scratch.tables,
            &scratch.runs[..n_runs],
            r,
            data,
            &mut scratch.chunk,
            &mut scratch.patches,
            &mut syms,
        );
        assert!(trial.0.is_ok());
        crate::tap(&syms,trial.1.bit_pos());
    }
    syms.clear();
