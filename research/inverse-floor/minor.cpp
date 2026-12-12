#include "minor.hpp"
struct Trial:Minor{
    void run(u m,u l){
        build(l);
        V<Byte> free(cells.size());
        u candidates=0;
        for(auto q:cells)candidates+=q.low+1<q.high;
        auto p=path(free),q=shortest(free);
        std::cout<<m<<' '<<l<<" cells "<<cells.size()<<" candidates "<<candidates<<" nodes "<<ident.size()<<" edges "<<edges.size()<<" longest "<<p.height<<" clause "<<p.clause.size()<<" min "<<q.clause.size()<<std::endl;
        for(u d=0;d<2;d++){
            std::fill(free.begin(),free.end(),0);
            u count=0;
            std::array<u,17> lengths{};
            while(count<1000){
                auto z=d?shortest(free):path(free);
                if(z.clause.empty())break;
                for(u c:z.clause)free[c]=1;
                lengths[z.clause.size()]++;count++;
                if(d&&edges.size()*std::size_t(count)>2500000u)break;
            }
            std::cout<<"method "<<d<<" packed "<<count<<' '<<std::count(free.begin(),free.end(),Byte(1))<<" mass";
            for(u j=0;j<lengths.size();j++)if(lengths[j])std::cout<<' '<<j<<'='<<lengths[j];
            std::cout<<std::endl;
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);
    std::ifstream src(argv[1],std::ios::binary);Trial g[2],b;
    for(u j=0;j<431;j++)for(u k=0;k<3;k++){
        u i,m;read(src,i);read(src,m);assert(j==i&&k==m);
        vec(src,b.a);vec(src,b.e);if(!m)g[0].append(b);g[1].append(b);
    }
    for(u i=0;i<2;i++){g[i].index();for(u h:{16u,11u})g[i].run(3*i,h);}
}
