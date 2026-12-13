void run_column(const char* dir,const char* file,int primary,int block) {
    std::ifstream src(std::string(dir)+"/"+file,std::ios::binary);assert(src);
    vector<Byte> l((std::istreambuf_iterator<char>(src)),{});
    Column c;c.n=l.size();c.primary=primary;
    array<int,256> count{},offset{};
    for(auto ch:l)++count[ch];
    for(int i=1;i<256;++i)offset[i]=offset[i-1]+count[i-1];
    for(int x=0;x<c.n;){int y=x+1;while(y<c.n && l[y]==l[x])++y;
        int ch=l[x];c.runs.push_back({x,offset[ch],y-x,ch});offset[ch]+=y-x;x=y;}
    Graph g(c);U crc=~0u;int previous=-1,streak=0;size_t size=0;
    for(auto ch:g.text){int copies=1,literal=ch;if(streak==4){copies=ch;literal=previous;previous=-1;streak=0;}
        else{streak=ch==previous?streak+1:1;previous=ch;}size+=copies;
        while(copies-->0){crc^=U(literal)<<24;for(int k=0;k<8;++k)crc=(crc<<1)^(crc>>31?0x04c11db7u:0);}}
    c.crc=~crc;assert(checked_bytes(c)==size);
    if(std::getenv("SEAMS")){
      for(int shift=-4;shift<=4;++shift){g.bar.assign(g.m,-1);g.anchor[0]=g.mark;
       for(int a=1;a<16;++a)g.anchor[a]=(g.mark+a*g.m/16+shift+g.m)%g.m;
       for(int a=0;a<16;++a){assert(g.bar[g.anchor[a]]<0);g.bar[g.anchor[a]]=a;}
       Input data(g,c,size);data.run(4,block,c);
      }
    }else{Input data(g,c,size);data.run(4,block,c);}
}
