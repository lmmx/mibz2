"""Pair M3 with the identical release archive and J3 audit hooks."""
import integrate as j

CANDIDATE = j.CANDIDATE.replace('mod tier;', 'mod fringebuild;')
GUARD = j.GUARD.replace('trial.data.spell', 'trial.spell')
TYPE = 'crate::fringebuild::playback::Decoder'
TAG = 'm3'


def install(src):
    for name in ['stamp.rs', 'playback.rs']:
        j.shutil.copyfile(j.HOME / name, src / name)
    text = (j.HOME / 'fringebuild.rs').read_text().split('#[cfg(starts)]')[0]
    text += '\n#[path="stamp.rs"] mod stamp;\n#[path="playback.rs"] pub mod playback;\n'
    (src / 'fringebuild.rs').write_text(text)


if __name__ == '__main__':
    base = j.Path(j.sys.argv[1]).resolve()
    assert not base.is_relative_to(j.ROOT) and base.name.startswith('whole-')
    for name in j.sys.argv[2:] or ['control', 'candidate']:
        assert name in ('control', 'candidate')
        j.build(name, base, j.sys.modules[__name__])
