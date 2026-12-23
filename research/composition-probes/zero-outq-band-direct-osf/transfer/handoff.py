"""Use the pinned construction and anchor walk, changing only the handoff."""

from pathlib import Path

HERE = Path(__file__).resolve().parent


def pages(src):
    text = (src / "open/out_tail_tour.rs").read_text()
    start = text.index("    fn run_out_u16_v2(")
    run = text[start:text.index("\n    }", start) + len("\n    }")]
    run = run.replace("fn run_out_u16_v2(", "fn chase_pages(")
    run = run.replace("        n: usize,\n", "").replace("        out: &mut [u8],\n", "")
    p = run.index("                let base = page_start(")
    q = run.index("                seg_tail_len[part] =", p)
    run = run[:p] + """                let dst = &mut self.pages[usize::from(tpage)];
                if len == QUANTUM {
                    dst[tlen..tlen + QUANTUM].copy_from_slice(&batch[lane]);
                } else {
                    dst[tlen..tlen + len].copy_from_slice(&batch[lane][..len]);
                }
""" + run[q:]
    start = text.index("fn trace_cycle(")
    cycle = text[start:text.index("\n}", start) + 2]
    return ("\nimpl Tape {\n    #[inline(never)]\n"
            "    #[allow(clippy::too_many_arguments)]\n" + run + "\n}\n\n"
            "#[inline(always)]\n" + cycle + "\n")


def split_interval(src, change):
    path = src / "open/interval_rle.rs"
    text = path.read_text()
    p = text.index("    if !o.rle_meta.valid", text.index("fn try_pre_tour_rle1"))
    q = text.index("    // 6. Run OSF", p)
    change(path, text[p:q], """    let saved_codes = o.lens.len();
    let saved_spelling = o.spelling.len();
    let final_n = prepare(o, n, m, mark, bits)?;
""")
    with path.open("a") as f:
        f.write("""
pub(super) fn prepare(
    o: &mut Kernel, n: usize, m: usize, mark: u32, bits: u32,
) -> Option<usize> {
""" + text[p:q] + "    Some(final_n)\n}\n")


def apply(src, arm, change, witness):
    split_interval(src, change)
    path = src / "open.rs"
    # Stock fallback always inverts unedited rows, including after a
    # speculative refusal. Only try_ticket explicitly requests metadata.
    change(path, "const ARM_HAS_W: bool = true;", "const ARM_HAS_W: bool = false;")
    change(path, "const ARM_HAS_E: bool = true;", "const ARM_HAS_E: bool = false;")
    with path.open("a") as f:
        f.write("\npub(crate) mod ticket;\n")
    ticket = (HERE / "ticket.rs").read_text().replace(
        "cfg!(early_links)", str(arm == "early").lower())
    if not witness:
        ticket = ticket.replace("#[cfg(ticket_witness)]", "#[cfg(any())]")
    else:
        ticket = ticket.replace("#[cfg(ticket_witness)]", "")
    (src / "open/ticket.rs").write_text(ticket + pages(src))

    pool = src / "placed/contiguous.rs"
    change(pool, "struct Buffer {", """struct Buffer {
    ticket: Option<Box<crate::open::ticket::Ticket>>,
    ready: bool,""")
    change(pool, "struct Decoder {", """struct Decoder {
    queues: Vec<u8>,
    local_tape: Option<Box<crate::open::ticket::Tape>>,""")
    change(pool, "        let ptr = b.orig_ptr;", """        let ptr = b.orig_ptr;
        buf.ready = false;""")
    old = "            buf.pre.reserve(n.saturating_sub(buf.pre.len()));"
    change(pool, old, """            if n >= 65_536 {
                let ticket = buf.ticket.get_or_insert_with(Default::default);
                if let Some(len) = s.inverse.try_ticket(&s.runs, n, ptr, &mut self.queues, ticket) {
                    buf.ready = true;
                    self.syms = b.syms;
                    return Some(Plan { end: br.bit_pos(), level, len, crc: b.crc });
                }
            }
""" + old)
    change(pool, """                Work::Finish(buf, dst, stored) => {
                    if buf.finish(dst, k)? != stored {""",
           """                Work::Finish(mut buf, dst, stored) => {
                    let actual = if buf.ready {
                        buf.ticket.as_mut()?.finish(dst, k, &mut decoder.local_tape)?
                    } else {
                        buf.finish(dst, k)?
                    };
                    if actual != stored {""")
