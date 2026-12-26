    #[test]
    fn orders_on_both_sides_of_the_guards() {
        let mut old=Kernel::default();
        let mut workspace=work();
        let mut built=0usize;
        let mut used=0usize;
        let mut cold=0usize;
        let mut seed=0x78a4f019be7fc523u64;
        let mut rand=|| {
            seed^=seed<<13;
            seed^=seed>>7;
            seed^=seed<<17;
            seed as usize
        };
        let mut visits=0;
        let mut low=0;
        for m in [32767,32768,32769,65535,65536,65537,1008*103,131071,131072,131073,262145] {
            for s in [204,205,206,503,1023] {
                let mut col=Vec::new();
                for i in 0..s {
                    let w=(i+1)*m/s-i*m/s;
                    let c=(i%11) as u8;
                    col.resize(col.len()+17+rand()%47,c);
                    for j in 0..w {
                        // Keep the mark thin and the thick runs disjoint.
                        let t=(i+j+2)%11;
                        let next=if t==(i+1)%11 && j+1==w { 23 } else { t as u8 };
                        col.push(next);
                    }
                }
                let p=col.len()-1;
                let hot=compare(&mut old,&mut workspace,&col,p,16);
                visits+=1;
                if hot.is_some(){
                    built+=1;
                    if old.bands.is_empty(){
                        assert!(m>32768 && s>=205);
                        used+=1;
                    } else {
                        low+=1;
                    }
                }
                let mut clean=Kernel::default();
                let mut buf=work();
                buf.fill(0xe4);
                let check=compare(&mut clean,&mut buf,&col,p,16);
                assert_eq!(hot,check);
                cold+=usize::from(check.is_some());
            }
        }
        eprintln!("order columns {visits} built {built} new {used} old {low} cold {cold}");
        assert_eq!(built,cold);
        assert!(used>=20 && low>=8);
    }
