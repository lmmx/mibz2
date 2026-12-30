# Front-only fused constructor Z ported onto 0.5.40 (research/composition-probes/p-fused-z-0540):
# pinned sources, schema-2 plan, frozen scorer synthetic cases, all four arms built (D and J),
# machine-code parity check, ab validation of the exact batch, and one decode of every input
# against its registered output hash. No timing.
validate-bench-p-fused-z-0540-i9:
    python3 -B research/composition-probes/p-fused-z-0540/i9/validate.py --dry
