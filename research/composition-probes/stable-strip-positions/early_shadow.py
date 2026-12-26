"""Test-only independent H81 in a private module; compare via the stable F bijection."""
from e7 import replace
from positions import ROOT,RANKS
import positions,gaps,compact_guides,gaps_shadow,early_b

def h81(control):
    ref=gaps.builder(positions.builder(control,"f03","whole"),"x72","whole")
    first=ref.index("fn project_gaps(")
    body=compact_guides.producer(ref[first:ref.index("#[cold]",first)],"h81")
    start=ref.rindex("#[inline(",0,ref.index("pub(super) fn position_nodes("))
    text=ref[:start]+"#[allow(clippy::too_many_arguments)]\n"+body
    text=replace(text,"fn project_gaps(","pub(super) fn project_gaps(")
    text=text.replace("super::CERTIFIED_WIDTH","super::super::CERTIFIED_WIDTH")
    assert "unsafe" not in text
    return "\nmod independent_h81 {\n    use super::flat_atom;\n"+text+"\n}\n"


def placed_cases(text):
    # Repeat the same raw geometry after assigning the cross-byte gap
    # before, between or after the two byte buckets.
    a=text.index("    fn sample(")
    b=text.index(" {",a)
    sig=text[a:b]
    text=replace(text,sig,sig+" {\n        placed(g,i,w,labels,extra,0)\n    }\n\n"+
        sig.replace("fn sample(","fn placed(").replace("extra: usize","extra: usize, placement: usize"))
    text=replace(text,"        let mut from = 0;","        let mut last_byte = 0;\n        let mut from = 0;")
    text=replace(text,"""            thin[c] += i[t];
            thick[c] += 1;
            words[3 * k + 1] = thin[c];
            rows[c] += i[t] + w[k];""","""            let bc=[c,last_byte,(c+last_byte)/2][placement];
            thin[bc] += i[t];
            rows[bc] += i[t];
            thick[c] += 1;
            words[3 * k + 1] = thin[c];
            rows[c] += w[k];
            last_byte=c;""")
    text=replace(text,"""        thin[255] += i[s];
        rows[255] += i[s];""","""        let bc=[255,last_byte,(255+last_byte)/2][placement];
        thin[bc] += i[s];
        rows[bc] += i[s];""")
    return text

def install(src,change,append,arm,test=False):
    f=src/RANKS
    text=f.read_text()
    original=text[:text.index("const WORDS: usize = 2;")]
    control=h81(original)
    mode="whole" if test else "census"
    assert original+early_b.generate(original,arm,mode)==text
    change(src,RANKS,"""    if let Some(triple) = project_gaps(ns,n,m,thin,thick,strips_raw,hdr,a,tape_limit,meta) {
        return triple;
    }""",(ROOT/"early_check.rs").read_text().rstrip())
    gaps_shadow.install(src,change,append,arm,test)
    if test:
        code=f.read_text().rstrip()
        assert code.endswith("}")
        head=code.index("mod rank_prefix_tests_gaps {")
        code=code[:head]+placed_cases(code[head:-1])+(ROOT/"guides_tests.rs").read_text()
        code+=(ROOT/"early_tests.rs").read_text()+"}\n"
        f.write_text(code)
    else:
        change(src,RANKS,"// INITIAL_CHECK","let mut visits = 0usize;\n    let mut markers=0usize;\n    let mut jumps=0usize;" if arm=="v92" else
               "let mut visits = 0usize;\n    let markers=0usize;\n    let jumps=0usize;")
        change(src,RANKS,"// VISIT_CHECK","visits += 1;")
        if arm=="v92":
            change(src,RANKS,"// MARK_CHECK","markers += 1;")
            change(src,RANKS,"// FIRST_MARK_CHECK","markers += 1;")
            change(src,RANKS,"// JUMP_CHECK","jumps += 1;")
        change(src,RANKS,"// CHECK_QUEUE",'eprintln!("early {} {} {} {}",visits,usize::from(tail>0),markers,jumps);')
    with f.open("a") as out:
        out.write(control)
