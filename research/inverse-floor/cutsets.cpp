#include "book.hpp"
#include <fstream>
using namespace std;
using namespace chains;
u read32(istream&f){u x;f.read((char*)&x,4);assert(f);return x;}
void summary(const Builder&b,u mark,u block){
    Book x(b,mark,4);
    Census screen(x);Cost c(x);
    auto run=[&](Rule r){
        auto q=screen.evaluate(r);
        u instructions=q.stored*4+c.candidates*4+u(x.graph.a.size())*12+8*x.graph.mass;
        u charge=q.literal+q.hot+x.shut+instructions+64;
        cout<<block<<'\t'<<b.k<<'\t'<<x.n<<'\t'<<x.rounds<<'\t'<<x.graph.mass<<'\t'<<x.graph.a.size()<<'\t'<<c.candidates<<'\t'<<c.used<<'\t'<<c.words<<'\t'<<x.shut<<'\t'<<(r.q==none?0:r.q)<<'\t'<<r.c<<'\t'<<r.len<<'\t'<<q.labels<<'\t'<<q.hot<<'\t'<<q.literal<<'\t'<<q.cold_payload<<'\t'<<q.stored<<'\t'<<q.commands<<'\t'<<charge<<'\n';
    };
    for(u p:{2,4,8,16})for(u ell:{1,4,8,16}){
        run({p,0,ell});run({2,p,ell});
    }
    run({none,0,1});
}
int main(int argc,char**argv){
    assert(argc==3||argc==4);
    ifstream in(argv[1],ios::binary),raw(argv[2],ios::binary);assert(in&&raw);
    u block=0;
    cout<<"block\tk\tn\tsteps\tm\tarcs\talarms\ttests\tflat\tfrozen\tq\tc\tell\tlabels\thot\tliteral\tpaidlit\tstored\tcommands\tB\n";
    while(in.peek()!=EOF){
        ++block;u r=read32(in);V<u>input(r);
        in.read((char*)input.data(),4*r);assert(in);
        Builder b(input);u mark=read32(raw);raw.seekg(b.n,ios::cur);
        for(u k:{0,8,16,32}){
            while(b.k<k)b.advance();
            summary(b,mark,block);
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&raw.peek()==EOF);
    cerr<<block<<" blocks checked\n";
}
