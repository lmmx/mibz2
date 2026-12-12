#include "invert.hpp"
#include "../suffix/forced.hpp"
#include <random>
using namespace turns;
int tested=0,valid=0;
void attempt(const Column& c,const Tape& t,int id=-1,std::ostream* z=nullptr){
    ++tested;
    auto u=ColumnWord::source(t);assert(u.n==c.n&&u.p==c.primary);
    Plateau p;
    if(!p.acquire(u)){
        if(z){
            assert(u.n==1&&u.p==0&&u.psi()[0]==0);
            *z<<id<<",1,1,1,0,0,1,1,0,0,0,0,0,0,1\n";
        }
        return;
    }
    ++valid;
    Invert v(p.b);v.apply(p);auto& w=v.out;
    auto a=u.psi(),f=u.labels(),b=w.psi(),g=w.labels();
    vector<int> map(u.n,-1);
    for(int i=0;i<u.n;i++)if(f[a[i]]!=f[i])map[a[i]]=0;
    int j=0,area=0,seen=0;
    for(int i=0;i<u.n;i++)if(!map[i])map[i]=j++;
    assert(j==p.m);
    for(int i=0;i<u.n;i++)if(map[i]>=0){
        auto x=v.abc[g[map[i]]];
        assert(x.letter==f[i]);
        int h=i;
        for(int k=0;k<x.height;k++){
            if(h==u.p){
                ++seen;assert(w.p==map[i]&&w.offset==k);
            }
            assert(f[h]==x.letter);h=a[h];++area;
        }
        assert(map[h]==b[map[i]]&&f[h]!=x.letter&&x.sign==(h>i?1:-1));
    }
    assert(seen==1&&area==u.n);
    if(!z)return;
    auto r=p.b;
    *z<<id<<','<<u.n<<','<<u.runs.size()<<','<<p.m<<','<<p.external.size()<<','<<r.digits<<','<<r.groups<<','<<r.top<<','<<r.depth<<','<<r.work<<','<<r.splits<<','<<r.pieces<<','<<r.orders<<','<<r.assign<<','<<w.runs.size()<<'\n';
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(c,make_tape(c));});
    std::mt19937 r(1109);
    for(int i=0;i<2000;i++){
        Bytes x;int m=2+r()%12;
        for(int k=1+r()%60;k;k--)x.insert(x.end(),1+r()%55,Byte(r()%m));
        auto c=i%3?from(x,r()%x.size()):encode(x);attempt(c,make_tape(c));
    }
    std::cerr<<tested<<" marks "<<valid<<" fixed-point-free\n";
    constexpr auto title="block,n,r,m,external,digits,groups,top,depth,merge,splits,pieces,order,zip,newruns\n";
    if(argc>1&&std::string(argv[1])=="forced"){
        std::cout<<title;
        for(int i=16;i<=1024;i*=2){auto c=forced::family(i);attempt(c,make_tape(c),i,&std::cout);}
    }else if(argc>1){
        std::cout<<title;
        for(int i=0;i<431;i++){
            auto p=stem(argv[1],i);attempt(read(p),Tape::load(p),i,&std::cout);
        }
    }
}
