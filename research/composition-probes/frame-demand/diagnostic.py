"""Diagnostic variants only. Each applied after demand.patch."""
from pathlib import Path
import sys
p = Path("src/placed/contiguous.rs")
if sys.argv[1] == "private":
    s = p.read_text()
    for name in ["fn give<T>", "fn borrow<T>", "fn queued("]:
        i = s.index("{", s.index(name))
        j = s.index("\n}", i) if "<T>" in name else s.index("\n    }", i)
        s = s[:i+1] + (" false" if "queued" in name else "") + s[j:]
    p.write_text(s)
else:
    assert sys.argv[1] == "toggle"
    p = p.with_suffix("") / "frames.rs"
    s = p.read_text().replace("        Frames {","        let frames = Frames {",1)
    s = s.replace("        }\n    }\n}\n\nstruct Stock",'''        };
        if std::env::var("EAGER").as_deref() == Ok("1") {
            frames.stock().start();
        }
        frames
    }
}

struct Stock''')
    assert "frames.stock().start();" in s
    p.write_text(s)
