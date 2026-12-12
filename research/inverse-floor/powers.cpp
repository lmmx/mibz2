#include "powers.hpp"
#include <random>
using namespace powers;
void synthetic(){
    std::mt19937 rnd{56240200};
    Spectrum s;
    for(u t=0;t<20000;t++){
        s.n=rnd()%32+1;s.label.assign(s.n,-1);
        u k=rnd()%8+1;
        s.positions.assign(k,{});
        for(u j=0;j<s.n;j++){
            u x=rnd()%(k+2);if(x>=k)continue;
            s.label[j]=int(x);s.positions[x].push_back(j);
        }
        s.solve();
        for(u j=0;j<s.n;j++)assert(s.direct(j)==s.spectrum[j].pairs);
    }
}
int main(int argc,char**argv){
    assert(argc==2);synthetic();
    std::ifstream in(argv[1],std::ios::binary);
    Delivery d;Spectrum s;
    std::cout<<"i\tk\tdirection\tpairs\tedges\tunresolved\tlevels\n";
    std::cerr<<"i\tm\tgroups\tvisits\tzero\tmoment\tfirst_clear\tfirst_acyclic\tconflict\tcycles\tmaxpower\tmaxvalue\n";
    for(u i=0;i<431;i++){
        d.load(in,i);s.init(d);s.solve();
        u f=s.n,g=s.n,conflict=0,cycles=0,mx=0;
        for(u j=s.n;j-->1;){
            auto&a=s.spectrum[j];
            if(j>1&&!a.pairs)f=j;
            if(j>1&&!a.stuck)g=j;
            conflict+=a.pairs!=0;cycles+=a.stuck!=0;
            if(!mx||a.pairs>=s.spectrum[mx].pairs)mx=j;
        }
        assert(!s.spectrum[1%s.n].stuck);
        std::cerr<<i<<'\t'<<s.n<<'\t'<<s.groups<<'\t'<<s.count<<'\t'<<s.spectrum[0].pairs<<'\t'
                 <<s.moment<<'\t'<<f<<'\t'<<g<<'\t'<<conflict<<'\t'<<cycles<<'\t'<<mx<<'\t'<<s.spectrum[mx].pairs<<'\n';
        for(u k=1;k<=4096;k=k<64?k+1:k*2){
            for(u sign:{0,1}){
                auto p=sign?(s.n-k%s.n)%s.n:k%s.n;
                auto z=s.spectrum[p];
                assert(z.pairs==s.direct(p));
                std::cout<<i<<'\t'<<k<<'\t'<<sign<<'\t'<<z.pairs<<'\t'<<z.edges<<'\t'<<z.stuck<<'\t'<<z.level<<'\n';
            }
        }
    }
    assert(in.peek()==EOF);
}
