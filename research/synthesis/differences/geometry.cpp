#include "tree.hpp"
using namespace tree;
struct Checks {
 long long columns=0,full=0,exhaustive=0;
 void run(const Column& c,int block) {
    ++columns;
    Truth z(c);
    if(int(z.row.size())!=z.n)return;
    ++full;
    auto orig=line(z.n);
    int base=z.count(orig);
    Best best(z);
    assert(best.k<=base);
    Switches q(c);
    int selected[3],actual[3];
    for(int i=0;i<3;i++){
        auto par=q.modify(z,i,selected[i]);actual[i]=z.count(par);
        assert(actual[i]<=base-selected[i]);
        assert(actual[i]>=best.k);
    }
    assert(selected[2]>=std::max(selected[0],selected[1]));
    if(z.n<=7) {
        int min=base;
        auto visit=[&](auto self,int x)->void {
            if(x==z.n){
                ++exhaustive;
                min=std::min(min,z.count(orig));
                return;
            }
            for(int u=0;u<x;u++){orig[x]=u;self(self,x+1);}
        };
        visit(visit,1);
        assert(min==best.k);
    }
    if(block<0)return;
    std::cout<<block<<','<<z.n<<','<<c.runs.size()<<','<<base<<','<<best.k<<','<<q.q.size()<<','<<q.probes;
    for(int i=0;i<3;i++)std::cout<<','<<selected[i]<<','<<actual[i];
    std::cout<<','<<best.cmp<<'\n';
 }
};
int main(int argc,char** argv){
    assert(argc==2);
    Checks ck;
    synthetic([&](const Column& c){ck.run(c,-1);});
    std::cerr<<"tiny "<<ck.columns<<" marked, "<<ck.full<<" full, "<<ck.exhaustive<<" parent trees\n";
    std::cout<<"block,n,r,line,optimal,eligible,probes,hashN,hashK,greedyN,greedyK,maxN,maxK,comparisons\n";
    for(int i=0;i<431;i++)ck.run(read(stem(argv[1],i)),i);
}
