            let loc=pair[0].0;
            let tag=(loc>>33) as u32;
            let dst=(loc&0x3ffff) as usize;
            let width=(((loc>>18)&32767)+1) as usize;
            let a=(tag>>19)&255;
            let wx=pair[1].0 as u32;
            let wy=(pair[1].0>>32) as u32;
