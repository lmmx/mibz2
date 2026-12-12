#include "refine.hpp"
#include <random>
using namespace refinement;
struct Experiment{
    Partition b;
    Variables v;
    u cycles=0;
    void run(const Spectrum&s,u number,bool print){
        b.init(s);v.make(s,0);
        for(u from=0;from<v.pairs.size();){
            u pow=v.pairs[from].p;u end=from+1;
            while(end<v.pairs.size()&&v.pairs[end].p==pow)end++;
            auto raw=v.solve(s,from,end,pow,0,false);
            if(raw.blocked||!print){
                cycles+=bool(raw.blocked);
                if(print)std::cout<<number<<'\t'<<pow;
                for(u j=0;j<4;j++){
                    b.setup(v.pairs,from,end,j);
                    auto simple=b.solve(true);auto strong=b.solve(false);
                    if(!j)assert(raw.blocked==simple.left);
                    assert(simple.left<=raw.blocked&&strong.left<=simple.left);
                    if(print)std::cout<<'\t'<<simple.left<<'\t'<<strong.left<<'\t'<<strong.cells<<'\t'<<strong.depth;
                    b.release();
                }
                if(print)std::cout<<'\n';
            }
            from=end;
        }
    }
};
void synthetic(){
    Spectrum s;Experiment t;
    std::mt19937 rnd{222222};
    for(u j=0;j<5000;j++){
        s.n=2+rnd()%15;s.label.assign(s.n,-1);
        u count=1+rnd()%6;s.positions.assign(count,{});
        for(u x=0;x<s.n;x++){
            u h=rnd()%(count+1);if(h==count)continue;
            s.label[x]=h;s.positions[h].push_back(x);
        }
        t.run(s,j,false);
    }
}
int main(int argc,char**argv){
    assert(argc==2);synthetic();
    Delivery d;Spectrum s;Experiment t;
    std::ifstream in(argv[1],std::ios::binary);std::cout<<"i\tp";
    for(auto m:{"raw","exit","entry","both"})for(auto v:{"weak","left","cells","depth"})std::cout<<'\t'<<m<<'_'<<v;
    std::cout<<'\n';
    for(u i=0;i<431;i++){
        d.load(in,i);s.init(d);if(s.positions.empty())continue;
        t.run(s,i,true);
    }
    assert(in.peek()==EOF&&t.cycles==14682);
    std::cerr<<t.cycles<<" individually unresolved plain graphs tested\n";
}
