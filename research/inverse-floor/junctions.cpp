#include "junction_read.hpp"
#include <chrono>
#include <fstream>
using namespace std;
using namespace junction;
static u read32(istream&x){
    u w;x.read((char*)&w,4);assert(x);return w;
}
uint64_t tiny(u sigma,u length){
    uint64_t checks=0;
    for(u n=1,size=sigma;n<=length;++n,size*=sigma)for(u w=0;w<size;w++){
        V<u>input;
        u q=w;
        for(u i=0;i<n;++i){
            byte_t a=q%sigma;q/=sigma;
            if(input.size()&&byte_t(input.back())==a)input.back()+=256;
            else input.push_back(256+a);
        }
        Compact b(input);Truth t(input,true);
        for(u j=0;j<32;j++){
            if(j)b.lift();
            assert(b.d==t.count[j]&&b.rows.size()==t.count[j+1]);
            Delivery d(b);d.audit(t);
            for(u p=0;p<n;p++){assert(d.answer(p)==t.answer(p));++checks;}
            Shelf s(d);s.audit(d,t,true);
        }
    }
    return checks;
}
static uint64_t ns(chrono::steady_clock::time_point t){
    return chrono::duration_cast<chrono::nanoseconds>(chrono::steady_clock::now()-t).count();
}
int main(int argc,char**argv){
    cerr<<"marked and shelf cases binary "<<tiny(2,10)<<" ternary "<<tiny(3,7)<<'\n';
    if(argc==1)return 0;
    ifstream in(argv[1],ios::binary),raw(argv[2],ios::binary);assert(in&&raw);
    u block=0;
    cout<<"block\tn\tr\tk\td\tnext\tv\tedges\tm\tls\tleft_mass\trs\tright_mass\tclosed\tendpoints\tparts\tscan\tcontinued\tjoins\tboth\tdouble_mass\tgraph_B\twork_B\tbuild_ns\tfragments\ttrails\tstore\tread_ns\tstore_ns\n";
    while(in.peek()!=EOF){
        ++block;u size=read32(in);
        V<u> input(size);
        in.read((char*)input.data(),4*size);assert(in);
        auto t=chrono::steady_clock::now();
        Compact b(input);
        auto elapsed=ns(t);
        u mark=read32(raw);Bytes ref(b.n);
        raw.read((char*)ref.data(),b.n);assert(raw);
        Truth truth(input,false);
        for(u j=0;j<32;++j){
            if(j){
                t=chrono::steady_clock::now();b.lift();elapsed=ns(t);
            }
            u ls=0,lm=0,rs=0,rm=0;
            for(auto&v:b.g.v){
                if(v.outdeg()>1){++ls;lm+=v.count();}
                if(v.indeg()>1){++rs;rm+=v.count();}
            }
            u frags=0,trails=0,store=0;
            uint64_t read_ns=0,store_ns=0;
            if(j==3||j==7||j==15||j==31){
                t=chrono::steady_clock::now();
                Delivery d(b);auto out=d.answer(mark);
                read_ns=ns(t);
                assert(out==ref);d.audit(truth);
                t=chrono::steady_clock::now();
                Shelf shelf(d);store_ns=ns(t);
                shelf.audit(d,truth,false);
                frags=d.fragments;trails=shelf.trails;store=shelf.data.size();
            }
            auto x=b.work;
            size_t graph=b.g.bytes()+b.rows.size()*sizeof(Record)+b.closed.size()*sizeof(Path)+b.l.size()*sizeof(Strip);
            cout<<block<<'\t'<<b.n<<'\t'<<size<<'\t'<<j<<'\t'<<b.d<<'\t'<<b.rows.size()<<'\t'<<b.g.v.size()<<'\t'<<b.g.e.size()<<'\t'<<b.g.mass<<'\t'<<ls<<'\t'<<lm<<'\t'<<rs<<'\t'<<rm<<'\t'<<b.closed.size()<<'\t'<<x.endpoints<<'\t'<<x.parts<<'\t'<<x.scan<<'\t'<<x.continued<<'\t'<<x.joins<<'\t'<<x.both<<'\t'<<x.junction_mass<<'\t'<<graph<<'\t'<<b.st.bytes()+b.aux.bytes()<<'\t'<<elapsed<<'\t'<<frags<<'\t'<<trails<<'\t'<<store<<'\t'<<read_ns<<'\t'<<store_ns<<'\n';
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&raw.peek()==EOF);
    cerr<<block<<" blocks, record "<<sizeof(Record)<<" path "<<sizeof(Path)<<" node "<<sizeof(Junction)<<"\n";
}
