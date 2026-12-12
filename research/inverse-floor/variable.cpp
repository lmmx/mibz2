#include "variable.hpp"
#include <random>
using namespace variable;
void check(const Spectrum&s,u p,bool path,const Outcome&z){
    // Independent slow test by simultaneous rounds of the known
    // relative ordering of all live ranks.
    V<u> exit(s.n,s.n),depth(s.n,0);u total=0;
    for(auto&g:s.positions)for(u x:g){
        auto y=(x+p)%s.n;
        if(path)while(s.label[y]==s.label[x]){
            if(x==y){assert(z.invalid);return;}
            depth[x]++;y=(y+p)%s.n;
        }
        exit[x]=y;total++;
    }
    assert(!z.invalid);u ties=0;
    V<V<u>> need(s.n);
    for(auto&g:s.positions)for(u x:g)for(u y:g)if(x!=y&&s.label[exit[x]]>=0
           &&s.label[exit[x]]==s.label[exit[y]]&&depth[x]==depth[y]){
        need[x].push_back(exit[x]);need[x].push_back(exit[y]);ties+=x<y;
    }
    assert(z.ties==ties);
    u arcs=0;
    for(auto&v:need){
        std::sort(v.begin(),v.end());v.erase(std::unique(v.begin(),v.end()),v.end());arcs+=v.size();
    }
    assert(arcs==z.arcs);
    Bytes ok(s.n,0);V<u> remain{total};
    for(;;){
        auto next=ok;auto left=remain.back();
        for(auto&g:s.positions)for(u x:g)if(!ok[x]){
            bool now=true;for(u t:need[x])now&=ok[t];
            if(now){next[x]=1;left--;}
        }
        if(left==remain.back())break;
        remain.push_back(left);ok.swap(next);
    }
    if(remain.size()==1&&total)remain.push_back(total);
    assert(remain.back()==z.blocked&&remain==z.counts);
}
void synthetic(){
    Spectrum s;Variables v;
    std::mt19937 rand{231212};
    for(u j=0;j<5000;j++){
        s.n=2+rand()%29;s.label.assign(s.n,-1);
        u k=1+rand()%6;s.positions.assign(k,{});
        for(u x=0;x<s.n;x++){
            u h=rand()%(k+1);if(h==k)continue;
            s.label[x]=int(h);s.positions[h].push_back(x);
        }
        v.run(s);
        for(u m=0;m<2;m++)for(u p=1;p<s.n;p++)check(s,p,m,v.small[m][p]);
    }
}
int main(int argc,char**argv){
    assert(argc==3);synthetic();
    std::ifstream in(argv[1],std::ios::binary);std::ofstream summary(argv[2]);
    Delivery d;Spectrum s;Variables v;
    std::cout<<"i\tmode\tpower\tties\tarcs\tblocked\tdepth\tinvalid\n";
    summary<<"i\tmode\tk\tgroups\tconflict\tcycles\tinvalid\ttotal\tpeak\tfirst\tdepth\tstuck\n";
    for(u i=0;i<431;i++){
        d.load(in,i);s.init(d);if(s.positions.empty())continue;
        v.run(s);
        for(u m=0;m<2;m++){
            for(u p=1;p<=64;p++){
                auto&r=v.small[m][p];
                std::cout<<i<<'\t'<<m<<'\t'<<p<<'\t'<<r.ties<<'\t'<<r.arcs<<'\t'<<r.blocked<<'\t'<<r.depth<<'\t'<<r.invalid<<'\n';
                if(p<=2){
                    std::cerr<<i<<' '<<m<<' '<<p;
                    for(auto x:r.counts)std::cerr<<" "<<x;
                    std::cerr<<"\n";
                }
            }
            auto&z=v.overall[m];
            summary<<i<<'\t'<<m<<'\t'<<s.n<<'\t'<<s.positions.size();
            for(u x:{z.conflict,z.cycles,z.invalid,z.total,z.peak,z.first,z.depth,z.stuck})summary<<'\t'<<x;
            summary<<'\n';
        }
    }
    assert(in.peek()==EOF&&summary);
}
