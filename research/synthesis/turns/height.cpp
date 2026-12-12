#include "height.hpp"
#include "../anonymous/test_tape.hpp"
#include <random>
using namespace turns;
int total=0,good=0,refuse=0;
void attempt(const Column&c,const Tape&t,int id=-1){
    auto u=ColumnWord::source(t);
    auto f=u.labels(),p=u.psi();vector<int> g(c.n);
    bool ok=true;
    for(int i=0;i<c.n;i++){g[p[i]]=i;ok&=i!=p[i];}
    Plateau v;++total;
    if(!v.acquire(u)){assert(!ok);++refuse;return;}
    assert(ok);++good;
    int m=0,area=0,j=0;
    for(auto& z:v.z){
        auto check=[&](const Side& s){
            for(int t=0;t<int(s.code.size());t++){
                auto h=s.code[s.reversed?s.code.size()-1-t:t];
                for(int k=0;k<h.w;k++){
                    while(j<c.n&&f[j]==f[g[j]])++j;
                    assert(j<c.n&&f[j]==z.letter);
                    int x=j;
                    for(int i=0;i<h.height;i++){
                        assert(f[x]==f[j]);
                        if(x==u.p)assert(m==v.root&&i==v.offset);
                        x=p[x];++area;
                    }
                    assert(f[x]!=f[j]&&((x>j)==s.reversed));
                    ++j;++m;
                }
            }
        };
        check(z.left);check(z.right);
    }
    assert(area==c.n&&m==v.m);
    if(id<0)return;
    auto b=v.b;
    std::cout<<id<<','<<u.n<<','<<u.runs.size()<<','<<v.m<<','<<v.external.size()<<','<<b.sides<<','<<b.rot<<','<<b.ends<<','<<b.digits<<','<<b.wraps<<','<<b.groups<<','<<b.top<<','<<b.depth<<','<<b.special<<','<<b.rises<<','<<v.root<<','<<v.offset<<'\n';
}
int main(int argc,char**argv){
    synthetic([](const Column&c){attempt(c,make_tape(c));});
    std::mt19937 g(1031);
    for(int it=0;it<3000;it++){
        Bytes x;int m=2+g()%46;
        for(int k=1+g()%33;k;k--)x.insert(x.end(),1+g()%24,Byte(g()%m));
        auto c=it%2?encode(x):from(x,g()%x.size());
        attempt(c,make_tape(c));
    }
    std::cerr<<total<<" trials "<<good<<" fixed-point-free "<<refuse<<" fixed\n";
    if(argc<2)return 0;
    std::cout<<"block,n,r,m,external,sides,rot,ends,digits,wrap,groups,top,depth,long,rising,root,offset\n";
    for(int i=0;i<431;i++){auto p=stem(argv[1],i);attempt(read(p),Tape::load(p),i);}
}
