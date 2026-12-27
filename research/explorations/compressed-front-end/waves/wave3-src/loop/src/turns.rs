// written by gen.py
unsafe extern "sysv64" {
    fn cfe_fuse_g16x12(c: *mut Ctx) -> u64;
    fn cfe_fuse_e16x12(c: *mut Ctx) -> u64;
    fn cfe_fuse_g16x8(c: *mut Ctx) -> u64;
    fn cfe_fuse_e16x8(c: *mut Ctx) -> u64;
    fn cfe_fuse_g16x16(c: *mut Ctx) -> u64;
    fn cfe_fuse_e16x16(c: *mut Ctx) -> u64;
    fn cfe_fuse_h16x12(c: *mut Ctx) -> u64;
    fn cfe_fuse_b16x12(c: *mut Ctx) -> u64;
    fn cfe_fuse_w16x12(c: *mut Ctx) -> u64;
    fn cfe_fuse_w16x16(c: *mut Ctx) -> u64;
}
pub static TURNS: &[(&str, unsafe extern "sysv64" fn(*mut Ctx) -> u64)] = &[
    ("g16x12", cfe_fuse_g16x12),
    ("e16x12", cfe_fuse_e16x12),
    ("g16x8", cfe_fuse_g16x8),
    ("e16x8", cfe_fuse_e16x8),
    ("g16x16", cfe_fuse_g16x16),
    ("e16x16", cfe_fuse_e16x16),
    ("h16x12", cfe_fuse_h16x12),
    ("b16x12", cfe_fuse_b16x12),
    ("w16x12", cfe_fuse_w16x12),
    ("w16x16", cfe_fuse_w16x16),
];
