 void run(U,int block,const Column& col) const {
  vector<Band> bands;for(auto a:g.dict.spans)bands.push_back({U(a[0]),U(a[1]),U(a[2])});
  vector<U> codes;for(auto q:bands)codes.push_back(q.h);
  vector<ThinRun> runs;for(auto r:col.runs){U n=r.len<=16?r.len:(col.primary>=r.source && col.primary<r.source+r.len);if(n)runs.push_back({n,U(r.symbol)});}
  vector<B> terminal(dict.size());for(U i=0;i<dict.size();++i)terminal[i]=g.dict.entries[i].bytes.back();
  vector<U> widths(g.dict.live_width.begin(),g.dict.live_width.end()),node_order(g.dict.node_order.begin(),g.dict.node_order.end());
  for(U arm=0;arm<5;++arm){
   auto handle=std::make_unique<BlockIR>();auto& b=*handle;
   vector<U> edge(g.m);vector<B> full(g.text.size()+S),output(decoded.size()+512);
   vector<Band> copy(bands.size());vector<U> bottom(bands.size()),pos(bands.size());vector<B> labels(g.m);
   std::unique_ptr<U[]> pending(new U[g.m]);std::unique_ptr<std::uint16_t[]> queue(new std::uint16_t[g.m]);std::unique_ptr<std::uint64_t[]> packets(new std::uint64_t[g.m]);
   vector<U> first(widths.size()),many(widths.size());
   Form f{codes.data(),runs.data(),U(bands.size()),U(runs.size()),U(dict.size()),copy.data(),bottom.data(),pos.data(),labels.data(),queue.get(),pending.get(),packets.get(),widths.data(),node_order.data(),U(widths.size()),first.data(),many.data(),arm!=0,32768,{},{},{},0};
   for(U a=0;a<16;++a)b.anchors[a]=g.anchor[a];
   b.m=g.m;b.bits=bits;b.mask=(1u<<bits)-1;b.e=edge.data();b.len=len.data();b.dict=dict.data();b.spelling=spelling.data();b.full=full.data();b.decoded=output.data();b.terminal=terminal.data();
   ir_count=0;labels_ir(&b,&f);auto input=ir_count;
   ir_count=0;bool ok=true;U original_m=b.m;
   if(arm==2)f.codes=2049;if(arm==3)b.m=262144;
   if(arm==4)f.max_width=0;
   ok=bands_ir(&b,&f);auto preparation=ir_count;
   b.m=original_m;f.codes=dict.size();f.max_width=32768;
   if(!ok){f.route=false;ir_count=0;assert(bands_ir(&b,&f));preparation+=ir_count;}
   ir_count=0;if(arm==1)bottom_ir(&b,&f);auto coordinates=ir_count;
   std::fill_n(ir_extra,18,0);ir_count=0;if(arm==1)join_ir(&b,&f);else ordinary_ir(&b,&f);auto wire=ir_count;auto sealing=ir_extra[14],coord=ir_extra[16];
   U records=arm==1?f.used:b.m;
   if(arm==1){
    U q=0,x=g.mark,words=0;
    for(U j=0;j<f.used;++j){auto v=packets[q];U n=(v>>18)&3;if(!n)n=4;
     for(U z=0;z<n;++z){assert(U(g.dict.code[x])==((v>>(20+11*z))&2047));assert(g.bar[x]==(z?-1:q<16?int(q):-1));x=g.f[x];++words;}q=v&262143;
    }assert(q==0 && x==U(g.mark) && words==b.m);
   }else assert(edge==original);
   ir_count=0;if(arm==1)route_ir(&b);else plain_ir(&b,4);auto walk=ir_count;
   ir_count=0;assemble_ir(&b);auto assembly=ir_count;
   assert(b.out==decoded.size() && !memcmp(output.data(),decoded.data(),b.out));assert(b.dispatch==records);
   U crc=~0u;for(U i=0;i<b.out;++i){crc^=U(output[i])<<24;for(U k=0;k<8;++k)crc=(crc<<1)^(crc>>31?0x04c11db7u:0);}assert(~crc==col.crc);
   std::cout<<block<<','<<arm<<','<<col.crc<<','<<b.out<<','<<b.m<<','<<records<<','<<input<<','<<preparation<<','<<coordinates<<','<<wire<<','<<walk<<','<<assembly<<','<<sealing<<','<<coord<<'\n';
  }
 }
