import Lake
open Lake DSL

package cfe_lanes where
  leanOptions := #[
    ⟨`autoImplicit, false⟩,
    ⟨`pp.unicode.fun, true⟩
  ]

@[default_target]
lean_lib CfeLanes where
  roots := #[`CfeLanes]
