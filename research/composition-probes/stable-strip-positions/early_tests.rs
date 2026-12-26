
    #[test]
    fn legal_parts_can_exceed_the_guard_when_joined() {
        for (a,b) in [(1,32767),(16384,16384),(16384,16385),(32768,32768)] {
            let v = sample(&[a,b], &[a,b], &[16], &[64], 0);
            assert_eq!(v.0, a + b <= 32768);
            assert_eq!(v.1, if v.0 { a + b } else { 0 });
        }
    }

    #[test]
    fn seam_mass_in_three_locations() {
        let mut checked=0;
        for s in 1..=3 {
            let labels = [205,7,205];
            for m in 1..=5 {
                let parts=gaps(s+1,m);
                for g in &parts {
                    for i in &parts {
                        let first = sample(g,i,&vec![17;s],&labels[..s],0);
                        assert!(first.0);
                        for placement in 1..=2 {
                            assert_eq!(placed(g,i,&vec![17;s],&labels[..s],0,placement), first);
                        }
                        checked+=1;
                    }
                }
            }
        }
        assert_eq!(checked,5778);
        for q in [0,1,5,11] {
            let a = [1,1,1,128];
            let b = [128,1,1,1];
            for (g,i) in [(&a,&b),(&b,&a)] {
                for placement in 0..3 {
                    assert!(placed(g,i,&[16,17+q,16],&[209,17,209],0,placement).0);
                }
            }
        }
        for s in [1,3,8,64,256,4095,4096,21844] {
            let mut front=vec![0;s+1];
            let mut end=vec![0;s+1];
            let dense=vec![1;s+1];
            front[0]=7;
            end[s]=7;
            let widths=vec![16;s];
            for labels in [vec![0;s],(0..s).map(|j| 255-j%256).collect()] {
                for (g,i) in [(&front,&end),(&end,&front),(&end,&end),(&dense,&dense)] {
                    assert!(sample(g,i,&widths,&labels,0).0);
                }
            }
        }
    }
