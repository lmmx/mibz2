bool tiny(const string& w,bool example){
    int n=w.size();
    vector<string> v;
    for(int j=0;j<n;j++)v.push_back((w+w).substr(j,n));
    sort(v.begin(),v.end());
    if(adjacent_find(v.begin(),v.end())!=v.end())return false;
    Column c;c.n=n;
    array<int,257> p{};
    for(Byte a:w)++p[a+1];
    partial_sum(p.begin(),p.end(),p.begin());
    for(int j=0;j<n;j++) {
        int b=Byte(v[j].back());
        if(v[j]==w)c.primary=j;
        if(j && c.runs.back().symbol==b)c.runs.back().len++;
        else c.runs.push_back({j,p[b],1,b});
        p[b]++;
    }
    if(example) {
        cerr<<"T="<<w<<" primary="<<c.primary<<" L=";
        for(auto& x:v)cerr<<x.back();
        cerr<<" runs="<<c.runs.size()<<endl;
    }
    for(int limit=0;limit<=(example?0:n);limit++)test(c,limit,0,false,example);
    return true;
}
int main(int argc,char** argv){
    if(argc==1) {
        int inputs=0,cases=0;
        for(int n=2,num=9;n<=9;n++,num*=3)for(int j=0;j<num;j++){
            string t;
            for(int k=0,q=j;k<n;k++,q/=3)t+=char('a'+q%3);
            if(tiny(t,false)){++inputs;cases+=n+1;}
        }
        cerr<<"primitive="<<inputs<<" limits="<<cases<<"\n";
        tiny("banana_bandana_banana_",true);
        tiny("aacbcacaca",true);
        return 0;
    }
    cout<<"block,crc,limit,n,runs,strips,m,U,new,steps,joins,ties,snapshots,single,full,both,changes,many_ties,extra_ties,conflicts,carry,reads,wasted,writes,bytes\n";
    int block=0;
    for(int i=1;i<argc;i++){
        ifstream src(argv[i],ios::binary);assert(src);
        vector<Byte> data((istreambuf_iterator<char>(src)),{});
        Reader in{data,0};uint64_t win=0;
        while(in.bit+48<data.size()*8){
            win=((win<<1)|in.read(1))&0xffffffffffffULL;
            if(win!=0x314159265359ULL)continue;
            Column c;
            try{c=unpack(in);}catch(Incomplete&){break;}
            win=0;if(c.n<65536) continue;
            checked_bytes(c);
            for(int limit:{0,8,16,24,32})test(c,limit,block,true);
            ++block;
        }
    }
    return block==0;
}
