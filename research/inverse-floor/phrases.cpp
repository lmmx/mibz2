#include "phrases.hpp"
using namespace burst;using namespace std;
int main(int argc,char**argv){
    assert(argc==3);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    Meridian b;Phrases p;Input s;u block=0;
    cout<<"block\th\tend\trate\tgate\tn\temitted\twords\tpool\tliteral\tspans\tops\tbytes\n";
    while(s.read(in,ref)){
        for(u h:{4,5,6,7,8,9,10,12,14,16,24,32}){
            b.setup<true>(s,h);
            assert(b.downward()&&b.immediate()&&b.orient());
            b.check(s,true);p.collect(b);
            for(u end:{0,1})for(u rate:{0,1})for(u gate:{1,2,3,4,5,6,7,8,9,10,12,16,20,24,32}){
                auto x=p.price(b,end,rate,gate);
                cout<<block<<'\t'<<h<<'\t'<<end<<'\t'<<rate<<'\t'<<gate<<'\t'<<s.n<<'\t'
                    <<x.emitted<<'\t'<<x.words<<'\t'<<x.pool<<'\t'<<x.literal<<'\t'<<x.spans<<'\t'<<x.ops<<'\t'<<x.bytes<<'\n';
            }
        }
        block++;
    }
    cerr<<block<<" marked orders x12 and 720 layouts\n";assert(block==431);
}
