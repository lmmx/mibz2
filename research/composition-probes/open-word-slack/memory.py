"""Untimed allocation accounting only. Use the existing test-side scratch accessor."""

from pathlib import Path
import shutil

base = Path("target/open-word-slack")
directory = base / "memory"
directory.mkdir(exist_ok=True)
for file in ("Cargo.toml", "Cargo.lock", "src", "examples", "tests", "benches"):
    source = base / "source" / file
    if source.is_file():
        shutil.copyfile(source, directory / file)
    else:
        shutil.copytree(source, directory / file, dirs_exist_ok=True)

src = directory / "src"
endpoint = src / "open/endpoint.rs"
text = endpoint.read_text()
old = "    #[cfg(test)]\n    pub(super) fn scratch(&self)"
assert text.count(old) == 1
endpoint.write_text(text.replace(old, "    pub(super) fn scratch(&self)"))
caller = src / "open.rs"
text = caller.read_text()
site = "        if ARM.get()==3 && INDUCE {"
assert text.count(site) == 1
caller.write_text(text.replace(site, """
        if INDUCE {
            println!("{} {} {} {} {} {} {} {} {} {} {} {}",
                ARM.get(),stats.steps,stats.rules,
                self.edges.capacity()*4,self.endpoint.scratch(),
                self.bands.capacity()*std::mem::size_of::<Band>(),
                self.inline16.capacity()*16,self.lens.capacity(),self.spelling.capacity(),
                self.spelling.len(),self.bands.len(),self.lens.len());
        }
""" + site))

study = src / "study.rs"
text = study.read_text().split("    let mut bad")[0]
study.write_text(text.replace(", time::Instant", "") + """
    ARM.set(2);
    let y=crate::decode(&data).unwrap();
    assert_eq!(expected.as_slice(),y.as_slice());
}
""")
