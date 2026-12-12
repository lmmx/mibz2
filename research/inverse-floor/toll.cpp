#include "toll.hpp"
using namespace std;using namespace toll;
int main(int argc,char**argv){
    assert(argc==3);
    for(u n=1;n<=10;n++)for(u i=0;i<300;i++){
        brute<2>(n,i);brute<3>(n,i);brute<5>(n,i);brute<8>(n,i);
    }
    cerr<<"12000 brute force caps and access schedules passed\n";
    u t=stoi(argv[2]);assert(t<=3);Layout g;Profile a;
    V<u> pool;
    if(t==3){
        each(argv[1],[&](u,const Block&z,const Lap&,const Bytes&data){
            if(pool.empty())pool.assign((data.size()+63)/64,0);
            g.make(z,t);
            for(auto r:g.edge)pool.at(r.key)+=r.width-u(z.p-r.x<r.width);
        });
        for(u x:pool)a.addunit(x);
        a.all=pool.size();
    }
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        if(!(i%100))cerr<<i<<"\n";
        g.make(z,t);
        a.local(z,l,g,t==3?&pool:nullptr);
    });
    a.print(t,cout);
}
