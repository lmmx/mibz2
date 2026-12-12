#include "../eliminate/join.hpp"
using namespace eliminate;
// The oracle sees the whole stable sort. It does not read or build any
// words. A calculation on just the active paths is wanted instead.
static std::string check(const Column&c,int i){
    GraphInput a;a.load(c);Graph g(a);
    VI step(g.n),owner(g.n),order;Bytes seen(g.r);
    for(int j=0;j<g.r;j++){
        auto &v=a.e[j];
        for(int k=0;k<v.w;k++){step[v.f+k]=v.l+k;owner[v.l+k]=j;}
    }
    int x=a.p;
    do{
        x=step[x];
        int k=owner[x];
        if(!seen[k]){seen[k]=1;order.push_back(k);}
    }while(x!=a.p);
    assert(int(order.size())==g.r);
    State<Length> t(a,g);
    t.run(order);auto&z=t.z;
    std::ostringstream s;
    s<<i<<','<<g.n<<','<<g.r<<','<<z.openings<<','<<z.visits<<','<<z.words<<','<<z.splices<<','<<z.duplicated<<','<<z.final<<','<<z.work<<','<<z.largest<<'\n';
    return s.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::cout<<"i,n,r,open,visits,words,splices,copy,spell,work,largest\n";
    vector<std::string> rows(431);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<431;i++)rows[i]=check(diag::read(diag::stem(argv[1],i)),i);
    for(auto&r:rows)std::cout<<r;
}
