driver=(d/'damage.rs').read_text()
if arm=='fj1':
    append(src/'block.rs',(d/'damage_reader.rs').read_text())
    driver=driver.replace('// REVIEW_BYTES','block::crosscheck(&raw);')
append(lib,driver)
