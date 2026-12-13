    constexpr int widths=1245184,node_order=1310720,first=1376256,many=1441792;
    int nn=g.dict.live_width.size();vector<int> firstband(nn),manyband(nn);
    auto produce=[&] {
        for(int a=0;a<256;++a)bands+=wire.miss(meta+17+a/16);
        if(!left)for(int j=0;j<nn;++j){int node=g.dict.node_order[j];bands+=wire.miss(node_order+j/16);bands+=wire.miss(widths+node/16);bands+=wire.miss(first+node/16);}
        int i=0;
        for(int node=0;node<nn;++node){
            bands+=wire.miss(widths+node/16);firstband[node]=i;
            if(left){bands+=wire.miss(first+node/16);bands+=wire.miss(many+node/16);}
            int remaining=g.dict.live_width[node];
            while(remaining){auto q=g.dict.spans[i];int t=g.dict.entries[q[2]].bytes.back();
                bands+=wire.miss(meta+t/16);bands+=wire.miss(meta+(t+1)/16);
                bands+=wire.miss(source+i/16);
                if(!left)bands+=wire.miss(first+node/16);
                bands+=descriptor(top,i);bands+=wire.miss(positions+i/16);
                bands+=wire.miss(meta+17+t/16);
                if(left)bands+=wire.miss(many+node/16);
                ++manyband[node];++i;remaining-=q[1];assert(remaining>=0);
            }
        }
        assert(i==nb);
    };
