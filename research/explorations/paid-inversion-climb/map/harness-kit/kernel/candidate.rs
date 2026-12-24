//! The round's candidate body: a round's patch replaces this file with a type implementing
//! `super::Hole` (it may wrap `super::Shipped` for the parts it keeps). The template is the
//! shipped body itself, so an unmodified tree times the shipped code against itself.
pub type Candidate = super::Shipped;
