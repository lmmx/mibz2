#include "canopies.hpp"
using namespace trees2;
static std::string trial(const Column&c,int i){
    GraphInput a;a.load(c);
    int m=0;while(a.e[m].l!=c.primary)m++;
    int j=int(a.e.size());
    Level x;Grammar g;
    x.in=a.F;x.out=a.L;
    for(auto&e:a.e)x.e.push_back({e.w,e.word});
    x.out[m]=j;x.e.push_back({1,0});
    x.v.push_back({{0,j},{0,j},0});x.mp=1;
    x.in.push_back(j);x.out.push_back(m);x.v.push_back({{j,j+1},{j,j+1},0});
    int k=0;int64_t work=0;
    for(;;){
        Round r(x,g);r.build();auto&y=r.y;
        work+=x.arcs();k++;
        assert(!r.z.rings);
        bool stop=y.arcs()==x.arcs()||y.mass()==1;
        x=std::move(y);if(stop)break;
    }
    assert(x.check(diag::Dense(c),c.primary,g)==x.mass());
    std::ostringstream o;
    o<<i<<','<<c.n<<','<<k<<','<<x.arcs()<<','<<x.mass()<<','<<x.v.size()<<','<<g.pairs.size()<<','<<work<<'\n';
    return o.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    vector<std::string> all(431);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<431;i++){
        all[i]=trial(diag::read(diag::stem(argv[1],i)),i);
    }
    std::cout<<"i,n,k,arcs,mass,vertices,joins,work\n";
    for(auto&s:all)std::cout<<s;
}
