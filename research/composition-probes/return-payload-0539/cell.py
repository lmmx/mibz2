change(ret,'    let mut at_x=0;','''    let table_len=(n as usize).div_ceil(16)*2;
    let lookup=tape.v.get_mut(tape.stop..tape.stop+table_len)?;''')
change(ret,'''        *row_mut::<WORDS>(image, k) = [base[c] + thin_before, id, from, w];''','''        *row_mut::<WORDS>(image, k) = [base[c] + thin_before, id, from, w];
        let h=2*(from>>4) as usize;
        lookup[h..h+2].copy_from_slice(&(last as u16).to_le_bytes());''')
change(ret,'''        while at_x < ns && strips_raw[3 * at_x] < end { at_x += 1; }''','''        let h = 2*(end>>4) as usize;
        let at_x=u16::from_le_bytes(lookup[h..h+2].try_into().unwrap()) as usize;''')
change(ret,'            at_x+=1;','')
if mode=='export':
    change(ret,'if l < ns && strips[3 * l] == rec[1]', 'if l < ns && (l+1==ns || (strips[3*l]>>4)!=(strips[3*l+3]>>4)) && strips[3 * l] == rec[1]')
