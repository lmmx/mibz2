    assert!(na!=0 && nb!=0 && first_b!=0 && (last as usize)<most && removed<n);
    a[4*first_a+2]|=na;
    a[4*first_b+2]|=nb<<16;
    a[2]=ta|(pb<<16);
