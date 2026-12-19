//! The arms besides A: A2 (a second verbatim copy, the control) and the flag variants of v.rs.
use crate::Front;

#[path = "a2.rs"]
mod a2;
#[path = "v.rs"]
mod v;
use v::{BLEND, BLENDV, DEFER, LAYOUT, NOIDX};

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
    ]
}
