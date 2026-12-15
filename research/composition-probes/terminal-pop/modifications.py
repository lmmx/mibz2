"""Target the narrow overlay only. Staging fails on source drift."""

def forward(helper, m, once):
    # Active top predecessors are < 2^16. Retired positions point
    # forward instead. No backward pass remains after the reduction.
    assert helper.count("a[p] = [p as u32 - 1, j as u32, w, 0]")==2
    helper=helper.replace("a[p] = [p as u32 - 1, j as u32, w, 0]",
                            "a[p] = [TAG + p as u32 + 1, j as u32, w, 0]")
    helper=once(helper,"a[s + 2][0] = p as u32;","a[s + 2][0] = 0; a[p][0] = TAG;")
    helper=once(helper,"if u < v {","""if u < v {
                    if py>=TAG {
                        // Both bottom mates already have the right slot.
                        a[x][0]=py;
                        a[x][3]=word;
                        a[y][0]=TAG+x as u32;
                        a[y][2]=v-u;
                        x=px as usize;
                        continue;
                    }""")
    helper=helper.split("// Recover forward order")[0]
    m=once(m, "let head=release_pop(a,x);","assert_eq!(x,0); let head=1u32;")
    m=once(m, "Narrow::BOTTOM] + in_node","Narrow::BOTTOM] - TAG + in_node")
    m=once(m, "id = Narrow::next(live, id, 0);","id = live[id as usize * 4] & 65535;")
    return helper,m


def bridge(helper,m,once):
    # Keep the top prefix as a complete list. This buys one uniform splice
    # implementing both the short move and the much more common exact tie.
    helper=once(helper,"a[p][0] = TAG;","""let first=(2*s+2) as u32;
    let initial=a[0][0]>>16;
    a[p][0]=(a[p][0]&MASK) | initial<<16;
    a[first as usize][0]&=!MASK;
    a[initial as usize][0]=(a[initial as usize][0]&!MASK) | p as u32;
    a[0][0]=first<<16;""")
    helper=once(helper,"TAG + p as u32 + 1,", "(p as u32-1) | (p as u32+1)<<16,")
    helper=once(helper,"a[p] = [TAG, j as u32, w, 0];","a[p] = [p as u32-1, j as u32, w, 0];")
    i=helper.index("} else if u < v {")
    k=helper.index("\n    }\n    *steps",i)
    helper=helper[:i]+"""}else{
            // Preserve X and remove Y on equality. In either case X
            // takes the same right neighbour, and the left neighbour
            // is either Y itself or its predecessor.
            let at=if u==v {(t&MASK) as usize}else{y};
            let next=(t>>16) as usize;
            a[next][0]=(a[next][0]&!MASK) | x as u32;
            a[at][0]=(a[at][0]&MASK) | (x as u32)<<16;
            a[x][0]=(t&!MASK) | at as u32;
            a[x][3]=word;
            a[y][2]=v-u;
            x=if px==y{x}else{px};
            y=if u==v{py}else{y};
        }"""+helper[k:]
    m=once(m,"assert_eq!(x,0); let head=(2*ns+2) as u32;","a[x][0]&=MASK; let head=a[0][0]>>16;")
    m=once(m,"id = live[id as usize * 4] & 65535;","id = live[id as usize * 4] >> 16;")
    return helper,m


def conditional(helper, once):
    i = helper.index("            if l >= TAG {")
    k = helper.index("\n        }else{", i)
    return helper[:i]+"""            // Slot zero on the lower side has no useful links.
            let anchored=l>=TAG;
            let r=if anchored {0}else{(l>>16) as usize};
            a[r][1]=(a[r][1]&!MASK) | y as u32;
            a[x][1]=if anchored {l}else{(l&MASK)|(y as u32)<<16};
            a[y][1]=if anchored {l.wrapping_add(rest)}else{(l&!MASK)|x as u32};
            y=if py==x{y}else{py};
""" + helper[k:]
