#include "inspect.hpp"
#include <chrono>
#include <fstream>
#include <iostream>
using namespace branch;
using namespace std;
u read32(istream &f){u w;f.read((char*)&w,4);assert(f.good());return w;}
uint64_t small(int sigma,int end){
    uint64_t checks=0;
    for(u n=1,max=sigma;n<=u(end);n++,max*=sigma)for(u x=0;x<max;x++){
        V<u> r;u z=x;
        for(u i=0;i<n;i++){
            u a=z%sigma;z/=sigma;
            if(!r.empty()&&byte_t(r.back())==a)r.back()+=256;else r.push_back(256+a);
        }
        Builder b(r);
        Truth t(r,true);
        for(u j=0;j<=K;j++){
            if(j)b.advance();
            t.check(b,true);
            Ready rd(b);
            for(u p=0;p<n;p++){assert(t.answer(p)==rd.decode(b,p));checks++;}
        }
    }
    return checks;
}
static uint64_t elapsed(chrono::steady_clock::time_point start){
    return chrono::duration_cast<chrono::nanoseconds>(chrono::steady_clock::now()-start).count();
}
int main(int argc,char**argv){
    cerr<<"marked output checks binary "<<small(2,10)<<" ternary "<<small(3,7)<<'\n';
    if(argc==1)return 0;
    assert(argc==3||argc==4);
    ifstream in(argv[1],ios::binary),raw(argv[2],ios::binary);
    assert(in&&raw);
    cout<<"block\tn\tr\tk\td\tplus\tvisits\tactive\tpackets\truns\tspell\tlongest\tchildren\tparts\tscanned\ttraced\tnodes\tweight\tcircuits\tbridges\tbuild_ns\tgraph_B\tdag_B\tbridge_B\n";
    u block=0;
    while(in.peek()!=EOF){
        ++block;
        u r=read32(in);
        V<u> input(r);
        in.read((char*)input.data(),4*r);assert(in.good());
        auto start=chrono::steady_clock::now();
        Builder b(input);
        uint64_t ns=elapsed(start);
        u mark=read32(raw);
        V<byte_t> ref(b.n);
        raw.read((char*)ref.data(),b.n);assert(raw.good());
        Truth truth(input,false);
        assert(ref==truth.answer(mark));
        u br=0;
        for(u j=0;j<=K;j++){
            if(j){
                start=chrono::steady_clock::now();
                b.advance();
                ns=elapsed(start);
                br+=b.moves.back().size();
            }
            auto x=b.stats.back();
            if(j==4||j==8||j==16||j==32){
                truth.check(b,false);
                Ready rd(b);
                assert(rd.decode(b,mark)==ref);
            }
            auto graph=b.g.node.size()*sizeof(State)+b.g.arc.size()*sizeof(Arc)+b.g.incoming.size()*sizeof(u);
            cout<<block<<'\t'<<b.n<<'\t'<<r<<'\t'<<j<<'\t'<<x.d<<'\t'<<x.next<<'\t'<<x.m<<'\t'<<x.active<<'\t'<<x.arcs<<'\t'<<x.runs<<'\t'<<x.spell<<'\t'<<x.longest<<'\t'<<x.children<<'\t'<<x.parts<<'\t'<<x.scanned<<'\t'<<x.visits<<'\t'<<x.new_nodes<<'\t'<<x.weighted<<'\t'<<b.circuits.size()<<'\t'<<br<<'\t'<<ns<<'\t'<<graph<<'\t'<<b.pool.size()*sizeof(Word)<<'\t'<<br*sizeof(Bridge)<<'\n';
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&raw.peek()==EOF);
    cerr<<block<<" verified, word size "<<sizeof(Word)<<" arc size "<<sizeof(Arc)<<" state size "<<sizeof(State)<<" bridge "<<sizeof(Bridge)<<'\n';
}
