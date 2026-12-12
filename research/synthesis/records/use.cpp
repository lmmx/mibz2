#include "transfer.hpp"
#include <random>
using namespace records;
int count=0;
void check(const Raw&r,const Bytes&a,const Column*c=nullptr,int id=-1){
    int m=a.size(),n=r.rank.size();
    Sweep s;Shift t;
    s.answer.resize(n);t.answer.resize(n);
    s.run<true>(r,m);t.run(r,m);
    assert(s.answer==t.answer);
    auto b=waves(r.rank,m,[](int,int){});
    Integrate g;g.build(r,b,m,a);
    if(c){
        diag::Dense d(*c);
        assert(g.perm==d.psi&&g.letters==d.f);
        int j=0;
        int end[256]={};
        for(int i=0;i<n;i++){
            int x=s.answer[i]>>24;
            assert(x<m&&c->runs[i].symbol==a[x]&&int(s.answer[i]&~tag)==j-end[x]);
            j+=r.width[i];end[x]=j;
        }
        auto&z=s.z;
        std::cout<<id<<','<<m<<','<<n<<','<<r.n<<','<<g.seams<<','<<z.transfers<<','<<z.bulk<<','<<z.zero<<','<<z.unit<<','<<z.longer<<','
        <<z.maxq<<','<<z.overflow<<','<<z.depth<<','<<z.cells<<','<<z.moves<<','<<z.clock<<'\n';
    }else{
        auto stack=a;Bytes l;
        for(int j=0;j<n;j++){
            int k=r.rank[j];Byte x=stack[k];
            std::rotate(stack.begin(),stack.begin()+k,stack.begin()+k+1);
            l.insert(l.end(),r.width[j],x);
        }
        diag::Dense d(diag::from(l,0));assert(g.perm==d.psi&&g.letters==d.f);count++;
    }
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::mt19937 rng(141);
    for(int m=1;m<=256;m++)for(int z=0;z<10;z++){
        Raw r;Bytes a(256);std::iota(a.begin(),a.end(),0);
        std::shuffle(a.begin(),a.end(),rng);a.resize(m);std::sort(a.begin(),a.end());
        for(int j=0;j<1024;j++){
            int k=z==0?0:z==1?m-1:z==2?(j/16)%m:int(rng()%m);
            int w=1+rng()%5;r.n+=w;r.rank.push_back(k);r.width.push_back(w);
        }
        check(r,a);
    }
    std::cerr<<"small "<<count<<'\n';
    std::cout<<"i,m,events,n,seams,spill,bulk,zero,one,long,maxq,deep,depth,octets,rotate,cost\n";
    for(int i=0;i<431;i++){
        auto t=Tape::load(stem(argv[1],i));Raw r(t);auto c=diag::read(stem(argv[1],i));
        check(r,t.alphabet,&c,i);
    }
}
