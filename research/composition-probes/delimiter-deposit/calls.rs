    fn front(&mut self, arm:usize, z:&Input,d:&crate::runs::Given,k:Kernels)->Option<usize>{
        match arm {
            0=>crate::runs::front_compact(z,&mut self.r,k).ok(),
            1=>crate::runs::split_front(z,&mut self.r,k),
            _=>crate::runs::supplied(z,d,&mut self.r,k,arm==3),
        }
    }
    fn first(&mut self,arm:usize,p:u32,n:usize)->(First,usize,outq::Heads,bool){
        if arm!=0 {
            return self.kernel.split_only(&self.r.split,n,p,&mut self.out);
        }
        let recs=self.r.records();
        let cap=OpenCells::cap(recs.len(),n,p).unwrap();
        if cap.m != u32::MAX && !crate::cells::lazy_counts_admit(recs.len(),n){
            assert!(within_cap(recs,p,LIMIT,cap));
        }
        self.out.resize(n+INLINE,0);
        assert!(records_injective(recs));
        self.kernel.construct_first_slot8(recs,p,cap,&mut self.out)
    }
