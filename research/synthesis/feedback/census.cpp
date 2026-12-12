#include "grow.hpp"
#include <sstream>
using namespace feedback;
static std::string run(const char*path,int block){
    auto c=diag::read(diag::stem(path,block));
    GraphInput a;a.load(c);
    Graph g(a);
    std::ostringstream o;
    auto show=[&](const std::string&name,const VI&p){
        Bill v(g,p);
        o<<block<<','<<g.n<<','<<g.r<<','<<g.mark[g.big].w<<','<<g.arcs.size()<<','<<name<<','
         <<v.mass<<','<<v.port<<','<<v.cut<<','<<v.alone<<','<<v.full<<','<<v.shorts<<','<<v.large<<','<<v.cross<<'\n';
    };
    auto wide=g.sizes(),natural=g.raw();
    show("N",natural);show("W",wide);
    std::reverse(natural.begin(),natural.end());show("Y",natural);
    for(bool rev:{false,true}){
        std::string b=rev?"-":"+";
        show(b+"D",g.dfs(rev));
        show(b+"N",Growth(g,rev).prescribed(natural));
        show(b+"W",Growth(g,rev).prescribed(wide));
        for(int k=0;k<6;k++)show(b+char('0'+k),Growth(g,rev).score(k));
        for(int k=0;k<3;k++)show(b+char('a'+k),Growth(g,rev).cheap(k));
    }
    return o.str();
}
int main(int argc,char**argv){
    if(argc<2)return 2;
    std::cout<<"b,n,r,mx,a,method,live,arcs,cut,one,full,shorts,big,livearcs\n";
    int n=argc>2?std::atoi(argv[2]):431;
    vector<std::string> rows(n);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<n;i++){
        rows[i]=run(argv[1],i);
        if(i%30==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
