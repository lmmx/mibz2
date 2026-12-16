// The historical probe copied #3196's finder byte for byte. Use the
// same checked-in module and keep its runtime dispatch and test suite.
#[path = "../../budgeted-multilane-entropy/src/finder.rs"]
mod original;
pub use original::*;
