#include "lexical.hpp"
using namespace std;using namespace burst;
int main(int argc,char**argv){
    assert(argc==3);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Meridian b;Lexical p;Input s;u block=0;wide checked=0;
    cout<<"block\th\tend\trate\tgate\tmode\tn\tocc\tclasses\tstr\tcomp\tcompB\tselected\tseparate\tcovered\tsingle\trefs\tpatch\tliteral\textra\tspans\tops\tbytes\n";
    while(s.read(in,ref)){
        for(u h:{6,8,10,12,16}){
            b.setup<true>(s,h);
            assert(b.downward()&&b.immediate()&&b.orient());b.check(s,true);
            for(u end:{0,1}){
                p.prepare(b,end,true);
                for(u rate:{0,1})for(u gate:{4,6,8,10,12,16,24}){
                    Lexical::Stat last{};
                    for(u mode:{0,1,2,3}){
                        if(mode!=1)p.select(rate,gate,mode>=2,mode>=3,mode>=2);
                        auto v=p.price(b,mode!=0);
                        if(mode==1)assert(v.literal==last.extra+last.literal&&!v.unresolved);
                        last=v;
                        cout<<block<<'\t'<<h<<'\t'<<end<<'\t'<<rate<<'\t'<<gate<<'\t'<<mode<<'\t'<<s.n<<'\t'<<p.seen<<'\t'<<p.word.size()<<'\t'
                            <<p.pool.size()<<'\t'<<p.compare<<'\t'<<p.maybe<<'\t'<<v.words<<'\t'<<v.separate<<'\t'<<v.covered<<'\t'
                            <<v.single<<'\t'<<v.refs<<'\t'<<v.unresolved<<'\t'<<v.literal<<'\t'<<v.extra<<'\t'<<v.spans<<'\t'<<v.ops<<'\t'<<v.bytes<<'\n';
                    }
                }
                checked+=p.checked;
            }
        }
        block++;
    }
    cerr<<block<<" x5 marked layouts and 560 prices. Independent prefix checks "<<checked<<"\n";assert(block==431);
}
