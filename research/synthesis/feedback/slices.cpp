#include "slicing.hpp"
#include <sstream>
using namespace feedback;
static std::string run(const char*path,int block){
    auto c=diag::read(diag::stem(path,block));GraphInput a;a.load(c);
    std::ostringstream o;
    for(int w:{0,1024,128,32,8}){
        auto v=capped(a,w);Graph g(v);
        auto show=[&](char name,const VI&p){
            Bill v(g,p);Geom f(g,p);
            assert(f.exits==f.split+v.port&&v.mass==f.live);
            o<<block<<','<<w<<','<<name<<','<<g.n<<','<<g.r<<','<<g.arcs.size()<<','<<v.mass<<','<<v.port
             <<','<<f.exits<<','<<f.split<<','<<f.one<<','<<f.whole<<','<<f.longs<<','<<f.letters<<','<<f.links
             <<','<<f.flight<<','<<f.maxlen<<','<<f.largest<<','<<f.maxIn<<','<<f.record<<','<<f.word<<'\n';
        };
        show('Q',Growth(g,false).cheap(1));
        if(!w||w==32){
            show('D',g.dfs());
            show('B',Growth(g,true).cheap(1));
        }
    }
    return o.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::cout<<"b,w,p,n,r,edges,live,cuts,exits,split,one,short,longs,letters,actions,flight,depth,wide,inputs,records,walk\n";
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> rows(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        rows[i]=run(argv[1],i);if(i%30==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
