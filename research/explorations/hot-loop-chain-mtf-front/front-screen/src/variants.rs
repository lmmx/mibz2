//! The arms besides A: A2 (a second verbatim copy, the control) and the flag variants of v.rs.
use crate::Front;

#[path = "a2.rs"]
mod a2;
#[path = "v5.rs"]
mod v5;
#[path = "v5w.rs"]
mod v5w;
#[path = "v.rs"]
mod v;
use v::{BLEND, BLENDV, DEFER, D_NOCNT, D_NOMOVE, D_NOREC, D_P1ONLY, LAYOUT, NOIDX, NOIDX2};

pub fn arms() -> Vec<(&'static str, Front)> {
    vec![
        ("A2", a2::front_avx2_u8 as Front),
        ("V0", v::front::<0> as Front),
        ("V1", v::front::<NOIDX> as Front),
        ("V2", v::front::<LAYOUT> as Front),
        ("V3", v::front::<BLEND> as Front),
        ("V3b", v::front::<BLENDV> as Front),
        ("V4", v::front::<DEFER> as Front),
        ("V12", v::front::<{ NOIDX | LAYOUT }> as Front),
        ("V13", v::front::<{ NOIDX | BLEND }> as Front),
        ("V123", v::front::<{ NOIDX | LAYOUT | BLEND }> as Front),
        ("V1234", v::front::<{ NOIDX | LAYOUT | BLEND | DEFER }> as Front),
        ("V1f", v::front::<NOIDX2> as Front),
        ("V5", v5::front as Front),
        ("V5w", v5w::front as Front),
        // diagnostics: not exact, timed only by `diag`
        ("Dnocnt", v::front::<D_NOCNT> as Front),
        ("Dnorec", v::front::<D_NOREC> as Front),
        ("Dnomove", v::front::<D_NOMOVE> as Front),
        ("Dnorec_nocnt", v::front::<{ D_NOREC | D_NOCNT }> as Front),
        ("Dnomove_norec_nocnt", v::front::<{ D_NOMOVE | D_NOREC | D_NOCNT }> as Front),
        ("Dp1only", v::front::<D_P1ONLY> as Front),
    ]
}
