"""Add the fused single-thread path, switched at run time, to an overlay copy of the crate."""
import sys
from pathlib import Path

out, here = Path(sys.argv[1]), Path(sys.argv[2])
lib = out / "src/lib.rs"
t = lib.read_text()
fn = t.index("pub(crate) fn decode_block_compact<I")
old = """        let done = s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
"""
new = """        let mut settled = None;
        let mut inverted = false;
        if FUSED_1T.load(std::sync::atomic::Ordering::Relaxed) {
            match s.inverse.invert_and_unrle_runs(
                &s.runs, n, b.orig_ptr, &mut s.ll, &mut s.rle_runs, k,
            ) {
                bwt::RunsInvertResult::FinishedCrc(crc) => settled = Some(crc),
                bwt::RunsInvertResult::Inverted => inverted = true,
                bwt::RunsInvertResult::NotHandled => {}
            }
        }
        let done = settled.is_some()
            || inverted
            || s.inverse.invert_runs(&s.runs, n, b.orig_ptr, &mut s.ll, k);
"""
at = t.index(old, fn)
t = t[:at] + new + t[at + len(old):]
ret = "            return finish(&s.ll, b.crc, k, out);\n"
at = t.index(ret, fn)
t = t[:at] + """            if let Some(computed) = settled {
                if computed != b.crc {
                    return Err(ErrorKind::BlockCrc { stored: b.crc, computed });
                }
                if out.is_empty() {
                    std::mem::swap(out, &mut s.ll);
                } else {
                    out.extend_from_slice(&s.ll);
                }
                return Ok(computed);
            }
""" + t[at:]
t += """
/// Research switch: the calling thread takes the fused settle
#[doc(hidden)]
pub static FUSED_1T: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
"""
lib.write_text(t)
(out / "examples/fused1t.rs").write_text((here / "probe.rs").read_text())
(out / "examples/reader1t.rs").write_text((here / "reader.rs").read_text())
