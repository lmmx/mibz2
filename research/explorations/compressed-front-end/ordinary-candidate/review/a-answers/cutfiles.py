import bz2, random, pathlib
R=pathlib.Path('/home/user/mibz2'); O=R/'target/cfe-text/a-answers/in'
rng=random.Random(77)
for name in ['corpora/other/text.bz2','corpora/other/cargo.bz2','corpora/other/rustc.bz2','corpora/wikidata.bz2','target/cfe-join/in/h06.bz2','corpora/other/records.bz2']:
    d=bz2.BZ2Decompressor().decompress((R/name).read_bytes(), 25_000_000)
    s=pathlib.Path(name).stem
    for lv,size,count in ((1,330_000,3),(1,150_000,3),(2,450_000,2),(3,620_000,1),(9,1_300_000,1)):
        for i in range(count):
            at=rng.randrange(max(1,len(d)-size))
            (O/f'{s}-{lv}-{size//1000}-{i}.bz2').write_bytes(bz2.compress(d[at:at+size],lv))
