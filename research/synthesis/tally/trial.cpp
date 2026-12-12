#include "inventory.hpp"
using namespace tally;
using std::cout;
int main(int argc,char** argv){
    if(argc<2)return 1;
    cout<<"block,w,lazy,n,r,tiles,entries,lookups,rank,inspect,opened,runs,letters,coarse,interior,steps,hits,valid,cuts,settled,products,pruned,stepsolve,groups,links,rounds,bytes,edits\n";
    for(int i=0;i<(argc>2?atoi(argv[2]):431);i++){
        auto k=stem(argv[1],i);
        auto c=diag::read(k);
        auto z=diag::project(c,counts(c));
        auto ref=diag::file(k+".block");
        for(int w:{1,8,32,128,512,2048})for(int l:{0,1}){
            Inv e(c,w);
            tally::Reader<Inv> d(e,l);
            auto result=d.solve();
            assert(!result.fault&&result.delta+4==Price(ref.size())&&result.delta==z.output&&result.edits==z.stats.edits);
            auto& a=e.b;auto& b=d.b;
            cout<<i<<","<<w<<","<<l<<","<<c.n<<","<<c.runs.size()<<","<<a.ntiles<<","<<a.entries<<","<<a.prefix<<","<<a.rank<<","<<a.inspect<<","<<a.opened<<","<<a.runs<<","<<a.letters<<","<<a.coarse<<","<<a.interior<<","<<a.steps<<","<<b.hits<<","<<b.valid<<","<<b.cuts<<","<<b.cert<<","<<b.products<<","<<b.prune<<","<<b.mass<<","<<b.chunks<<","<<b.links<<","<<b.passes<<","<<result.delta<<","<<result.edits<<"\n";
        }
    }
}
