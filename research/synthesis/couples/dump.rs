impl Pages {
    fn export(&self,k:&Kernel,n:usize,p:u32){
        let mut v=Vec::new();
        for x in [n,p as usize,self.first.m as usize,self.first.mark as usize,k.bands.len(),k.lens.len()]{
            v.extend_from_slice(&(x as u32).to_le_bytes());
        }
        for &b in &k.bands{
            for x in [b.end(),b.dst(),b.code()]{v.extend_from_slice(&x.to_le_bytes());}
        }
        for i in 0..k.lens.len(){
            let len=k.lens[i];
            let w=if len==LONG{long_word(&k.inline16[i],&k.spelling)}
               else{&k.inline16[i][..len as usize]};
            v.extend_from_slice(&(w.len()as u32).to_le_bytes());
            v.extend_from_slice(w);
        }
        for i in 0..self.first.m {
            v.push(self.shelf[self.physical(i)as usize/P]as u8);
        }
        std::fs::write(format!("g/{}.bands",self.key),v).unwrap();
    }
}
