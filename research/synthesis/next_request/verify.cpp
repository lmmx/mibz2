#include "seek.hpp"
using namespace exposed;
int tests=0;
static std::string solve(const Column&c,int id){
    GraphInput a;a.load(c);Graph g(a);
    Seek z(a,g);int period=z.serve();
    VI step(g.n),owner(g.n),order,first;
    Bytes seen(g.r);
    for(int j=0;j<g.r;j++){
        auto&v=a.e[j];for(int k=0;k<v.w;k++){step[v.f+k]=v.l+k;owner[v.l+k]=j;}
    }
    int x=a.p,i=0;
    do{
        x=step[x];int v=owner[x];
        if(!seen[v]){
            seen[v]=1;order.push_back(v);first.push_back(i);
        }
        i++;
    }while(x!=a.p);
    assert(order==z.sequence&&first==z.where&&i==period);
    if(id<0){tests++;return {};}
    auto&h=z.h;auto&b=z.z;
    assert(i==c.n&&b.visits==h.requests);
    std::ostringstream s;
    s<<id<<','<<g.n<<','<<g.r<<','<<b.openings<<','<<b.visits<<','<<b.words<<','<<b.splices<<','<<b.duplicated<<','<<b.final<<','<<b.work<<','<<b.largest
     <<','<<h.changes<<','<<h.wide<<','<<h.nonhead<<','<<h.largest<<','<<h.revisits<<','<<h.peek<<','<<h.writing<<','<<h.detached
     <<','<<h.still<<','<<h.live<<','<<h.missed<<'\n';
    return s.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    diag::synthetic([](const Column&c){solve(c,-1);});
    std::cerr<<"small "<<tests<<'\n';
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> all(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++)all[i]=solve(diag::read(diag::stem(argv[1],i)),i);
    std::cout<<"i,n,r,open,visits,words,splices,copy,spell,work,largest,changes,wide,nonhead,long,revisit,again,writing,detach,still,live,missed\n";
    for(auto&s:all)std::cout<<s;
}
