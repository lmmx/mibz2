//! Changes to the ordinary route: `admit`, the question whether Open may take a block, asked once and answered by a count; `rows`,
//! the LF table filled eight rows at a time; and `fours`, the scan for RLE1's runs in the inverted block. `craft` makes blocks to test them on.
pub mod admit;
pub mod craft;
pub mod fours;
pub mod rows;
