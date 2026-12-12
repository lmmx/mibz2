#include "minor.hpp"
struct Test:Minor{
    void count(u label,u h){
        build(h);
        V<double> path(ident.size(),1),next(ident.size()),val(cells.size(),1),after(cells.size());
        V<Edge> pairs;
        for(auto d:edges)pairs.push_back({at[d.a],at[d.b]});
        std::sort(pairs.begin(),pairs.end());pairs.erase(std::unique(pairs.begin(),pairs.end()),pairs.end());
        V<double> prev(ident.size());
        for(u l=1;l<=h;l++){
            std::fill(next.begin(),next.end(),0.);
            std::fill(after.begin(),after.end(),0.);
            for(auto [x,y]:pairs)after[y]+=val[x];
            for(auto d:edges)next[d.b]+=path[d.a];
            double n=std::accumulate(next.begin(),next.end(),0.0);
            if(l==h){
                std::cout<<label<<' '<<h<<" pairs "<<pairs.size()<<" paths "<<n<<" base "<<std::accumulate(after.begin(),after.end(),0.0)<<'\n';
            }
            for(auto c:cells){
                double x=std::accumulate(next.begin()+c.low,next.begin()+c.high,0.);
                std::fill(next.begin()+c.low,next.begin()+c.high,x);
            }
            path.swap(next);val.swap(after);
        }
    }
};
int main(int argc,char**argv){
    assert(argc==2);std::ifstream src(argv[1],std::ios::binary);Test g[2],b;
    for(u j=0;j<431;j++)for(u k=0;k<3;k++){
        u i,m;read(src,i);read(src,m);assert(j==i&&k==m);
        vec(src,b.a);vec(src,b.e);if(!m)g[0].append(b);g[1].append(b);
    }
    for(u i=0;i<2;i++){g[i].index();for(u h:{20u,18u,16u,15u,14u,13u,12u,11u})g[i].count(3*i,h);}
}
