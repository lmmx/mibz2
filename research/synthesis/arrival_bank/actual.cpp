#include "resident.hpp"
#include <sstream>
static std::string trial(const Column&c,int i,const std::string&path=""){
    feedback::GraphInput e;e.load(c);physical::Machine m(e);
    auto raw=m.run();
    diag::Dense d(c);int x=c.primary;
    for(auto b:raw){assert(b==d.f[x]);x=d.psi[x];}
    if(i<0)return {};
    auto &p=m.p;
    assert(d.period==c.n&&m.probes==p.count);
    diag::Bytes again;unsigned y=0;
    do{y=p.read(y,again,c.n);}while(y);
    assert(again==raw);
    auto out=d.scalar(c.primary);
    assert(out&&diag::crc(*out)==c.crc);
    auto truth=diag::file(path+".block");assert(truth.size()==out->size()+4&&std::equal(out->begin(),out->end(),truth.begin()+4));
    std::ostringstream s;
    s<<i<<','<<c.n<<','<<p.count<<','<<p.opened<<','<<p.entries<<','<<m.word.size()<<','<<m.moves<<','<<p.pool.size()
     <<','<<*std::max_element(p.slots,p.slots+4)<<','<<*std::max_element(p.words,p.words+4)<<','<<p.head.probes<<','<<p.head.furthest<<'\n';
    return s.str();
}
int main(int argc,char**argv){
    if(argc!=2)return 2;
    int count=0;
    diag::synthetic([&](const Column&c){trial(c,-1);count++;});
    std::cerr<<"tiny "<<count<<'\n';
    std::cout<<"block,n,live,cuts,words,peak,moves,spells,slots,records,probes,far\n";
    std::vector<std::string> rows(431);
    #pragma omp parallel for schedule(dynamic)
    for(int i=0;i<431;i++){
        auto path=diag::stem(argv[1],i);
        rows[i]=trial(diag::read(path),i,path);
        if(i%40==0)std::cerr<<i<<'\n';
    }
    for(auto&s:rows)std::cout<<s;
}
