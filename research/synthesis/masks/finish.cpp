#include "terminal.hpp"
#include "../obstruction/chain.hpp"
#include <random>
using namespace masks;
int total=0,declined=0,legal=0,shorter=0,hidden=0,edited=0,rounds=0;
std::optional<Bytes> solve(const Column& c,int price,int id){
    ++total;
    auto d=project(c,counts(c));
    if(d.unfinished){++declined;return {};}
    groups::Plan p;p.load(c,price);
    int extra=0;
    if(!d.edits.empty()){
        auto q=exclude(p,d.edits);
        extra=p.mass-q.mass;
        p=std::move(q);edited+=extra;
    }
    groups::Contacts a(p);a.form();Graph g;g.from(a);
    Outside o;o.prepare(c,p,g,d.edits);
    Solve s;
    if(!s.form(std::move(g))){
        if(!s.simple)std::abort();
        ++hidden;return {};
    }
    rounds+=s.passed;
    auto y=o.generate(s,d.output);
    if(!y)++shorter;
    else ++legal;
    if(id!=-1){
        std::cout<<id<<','<<price<<','<<c.n<<','<<c.runs.size()<<','<<d.output<<','<<d.edits.size()<<','<<extra<<','<<p.mass<<','<<p.g.size()<<','<<int(a.e.size())<<','
                 <<s.terms<<','<<s.passed<<','<<s.loops<<','<<s.powers<<','<<s.vertices<<','<<s.arcs<<','<<s.labels<<','<<s.names<<','<<s.fringes<<','<<s.joins<<','<<s.refs<<'\n';
    }
    return y;
}
void test(const Column& c,int price,int id=-1){
    auto z=solve(c,price,id);
    Dense a(c);auto wanted=a.period==c.n?a.scalar(c.primary):std::nullopt;
    if(z!=wanted){
        std::cerr<<"mismatch "<<total<<' '<<c.n<<' '<<c.primary<<' '<<price<<' '<<a.period<<' '<<bool(z)<<' '<<bool(wanted)<<"\n";std::abort();
    }
}
int main(int argc,char**argv){
    auto head=[](){
        std::cout<<"block,price,n,r,decoded,edits,forced,sites,v,e,terminals,passes,loops,powers,vertices,arcs,rimlabels,corelabels,rimbands,zip,lookup\n";
    };
    if(argc==1){
        synthetic([](const Column& c){for(int k:{0,1,-1})test(c,k);});
        std::mt19937 d(37);
        for(int i=0;i<9000;i++){
            Bytes b;
            for(int j=1+d()%40;j>0;j--)b.insert(b.end(),1+d()%12,Byte(d()%8));
            auto c=i%2?from(b,d()%b.size()):encode(b);
            test(c,int(d()%8));
        }
    }else if(std::string(argv[1])=="forced"){
        head();
        for(int n:{128,2025,449999}){
            Bytes b{2};
            b.insert(b.end(),n-1,1);b.insert(b.end(),n,0);b.push_back(1);
            for(int k:{-16,16})test(from(b,0),k,-n);
        }
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain f(a,k,m);
            for(int c:{-16,16})test(from(f.l,0),c,-k);
        }
    }else{
        head();
        for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
            auto path=stem(argv[1],i);auto c=read(path);auto ref=file(path+".block");
            for(int price:{-16,8,16,32}){
                auto b=solve(c,price,i);
                if(!b||b->size()+4!=ref.size()||!std::equal(b->begin(),b->end(),ref.begin()+4)||crc(*b)!=c.crc){
                    std::cerr<<"pinned mismatch "<<i<<' '<<price<<"\n";std::abort();
                }
            }
        }
    }
    std::cerr<<total<<" trials, "<<legal<<" accepted, "<<declined<<" unfinished, "<<hidden<<" hidden, "<<shorter<<" exterior short, "<<edited<<" count positions exposed, "<<rounds<<" passes\n";
}
