#include "trie.hpp"
using namespace markers;
long long cases=0,mass=0,runs=0,marks=0,frames=0;
void same(const Column& x,const Column& y){
    assert(x.n==y.n&&x.primary==y.primary&&x.runs.size()==y.runs.size());
    for(int j=0;j<int(x.runs.size());j++){
        auto a=x.runs[j],b=y.runs[j];
        assert(a.source==b.source&&a.symbol==b.symbol&&a.len==b.len&&a.dest==b.dest);
    }
}
Bytes verify(const vector<int>& d,const Route& r,const Column& c){
    auto& a=r.a;
    Dense p(c);assert(p.period==c.n);
    auto z=p.scalar(c.primary);assert(z&&int(z->size())==c.n);
    auto& b=*z;
    vector<int> x,y;
    for(int j=0;j<c.n;j++){
        if(b[j]==5)x.push_back(j);
        if(b[j]==8)y.push_back(j);
        if(j>1)assert(b[j]!=b[j-1]);
    }
    // No access to d, c, r, or the remaining bytes for this map.
    auto ranked=Physical(a.m,a.b).read(x,y);
    if(ranked!=decode(d)){
        std::cerr<<"bad ranks "<<a.m<<' '<<a.b<<"\n";std::abort();
    }
    // Compare the return to C0 with stable sorting on the tags
    // of the individual jobs.
    vector<int> lf(c.n),order(r.jobs.size()),start(r.jobs.size());
    for(int i=0;i<c.n;i++)lf[p.psi[i]]=i;
    std::iota(order.begin(),order.end(),0);
    std::stable_sort(order.begin(),order.end(),[&](int i,int j){
        auto u=r.jobs[i],v=r.jobs[j];return std::tie(u.key,u.r,u.f)<std::tie(v.key,v.r,v.f);
    });
    int t=0;
    for(int j:order){start[j]=t;t+=r.jobs[j].w;}
    assert(t==a.n);
    for(int i=0;i<int(r.jobs.size());i++){
        auto u=r.jobs[i];
        for(int j=0;j<u.w;j++){
            int x=u.source+j;
            do{x=lf[x];}while(x>=a.n);
            assert(x==start[i]+j);
        }
    }
    return std::move(b);
}
void check(const vector<int>& d,int group,bool deep){
    Physical a(d.size(),group);Route r(a);r.compile(d);
    Writer z(a.at[0][a.q]),u(a.at[0][a.q]);
    Make(r).build(z);Make(r).build(u,true);
    same(z.c,u.c);
    ++cases;mass+=z.c.n;runs+=z.c.runs.size();marks+=a.m;
    if(deep){verify(d,r,z.c);++frames;}
}
int main(int argc,char**argv){
    if(argc>1){
        if(argc<4)return 2;
        int m=std::stoi(argv[2]),b=std::stoi(argv[3]);
        if(m<1||m>2048||b<1||b>32)return 2;
        std::mt19937 deck(713);vector<int> d;
        for(int k=m;k>0;k--)d.push_back(deck()%k);
        Physical a(m,b);Route r(a);r.compile(d);
        Writer z(a.at[0][a.q]);Make f(r);f.build(z);
        auto& c=z.c;
        std::cout<<m<<','<<b<<','<<a.q<<','<<a.d<<','<<a.n<<','<<r.jobs.size()<<','<<r.w.bins<<','<<r.w.cross<<','<<z.trie.size()<<','<<z.built<<','<<c.n<<','<<c.runs.size()<<','<<c.primary;
        if(std::string(argv[1])=="dry"){std::cout<<",0\n";return 0;}
        auto y=verify(d,r,c);
        std::cout<<','<<std::hex<<crc(y)<<"\n";
        if(argc==4){
            std::ofstream g(argv[1],std::ios::binary);
            g.write(reinterpret_cast<const char*>(y.data()),y.size());return !g;
        }
        auto v=read(argv[1]);same(v,c);assert(v.crc==crc(y));
        std::cerr<<"exact bzip2 column and marker distances\n";return 0;
    }
    for(int k=1;k<=7;k++){
        vector<int> p(k);std::iota(p.begin(),p.end(),0);
        do{for(int b=1;b<=k;b++)check(encode_order(p),b,true);}while(std::next_permutation(p.begin(),p.end()));
    }
    std::mt19937 deck(436);
    for(int i=0;i<1000;i++){
        int m=1+deck()%140;
        vector<int> d;
        for(int k=m;k>0;k--)d.push_back(deck()%k);
        check(d,1+deck()%32,i<250);
    }
    std::cout<<cases<<" compared run layouts including "<<frames<<" dense and marker checks, "<<marks<<" input digits, "<<runs<<" runs, "<<mass<<" sites\n";
}
