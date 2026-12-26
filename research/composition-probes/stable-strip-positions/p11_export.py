"""A trace of W1's unchanged query domain before its dictionary edit."""
def observe(src,change,append):
    path="src/open.rs"
    old="        Some((stats, r.mark, bits))"
    change(src,path,old,"        p11_queues(self, r, &cursors, out, bits);\n"+old)
    append(src,path,"p11_check.rs")
    path="src/open/interval_rle.rs"
    for old,new in [
        ("    let mut decline_reason = 0usize;", "    if ORDERED { prefix_trace(o,n,m,bits); }"),
        ("            // 3. Suffix doublet", "            let first_count = hits.len();"),
        ("            // 4. Interior bands", "            let second_count = hits.len();"),
        ("            // 5. Sort & Sound Guard", "            if ORDERED { prefix_hits(first_count,second_count,hits); }")
    ]:
        change(src,path,old,new+"\n"+old)
    append(src,path,"p11_trace.rs")
