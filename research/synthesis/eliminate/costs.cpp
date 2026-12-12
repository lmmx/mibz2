#include "join.hpp"
#include <sstream>
using namespace eliminate;
template<class F>static void choices(const Graph&g,F accept){
    auto n=g.raw(),s=g.sizes(),d=g.dfs();
    accept('L',n);accept('H',s);accept('D',d);
    std::reverse(n.begin(),n.end());std::reverse(s.begin(),s.end());std::reverse(d.begin(),d.end());
    accept('R',n);accept('S',s);accept('B',d);
}
static std::string solve(const Column&c,int i){
    GraphInput a;a.load(c);Graph g(a);std::ostringstream o;
    VI df=g.dfs();
    choices(g,[&](char p,const VI&order){
        for(int q:{0,1}){
            State<Length> h(a,g,q?&df:nullptr);h.run(order);
            auto &z=h.z;
            if(q)assert(z.auto_open==0);
            o<<i<<','<<g.n<<','<<g.r<<','<<p<<','<<q<<','<<z.openings<<','<<z.auto_open<<','<<z.visits<<','<<z.self<<','<<z.largest
             <<','<<z.splices<<','<<z.ties<<','<<z.both<<','<<z.work<<','<<z.transport<<','<<z.duplicated<<','<<z.words<<','<<z.one
             <<','<<z.final<<','<<z.frontier<<','<<z.longest<<'\n';
        }
    });
    return o.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::cout<<"i,n,r,order,fixed,cuts,auto,live,self,largest,join,tie,both,work,short,copy,words,one,store,frontier,maxlen\n";
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> rows(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        rows[i]=solve(diag::read(diag::stem(argv[1],i)),i);
        if(i%40==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
