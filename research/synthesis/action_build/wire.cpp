#include "run.hpp"
#include "clock_tiles.hpp"
using namespace cone;
namespace act=actions;
int main(int argc,char **argv){
    if(argc!=2)return 2;
    auto books=make_unique<act::Compiled[]>(6);
    auto dict=make_unique<act::Dictionary[]>(6);
    auto compiler=make_unique<act::Compiler>();
    act::Codes codes[6];
    I packets[2]{},cuts[2]{},bytes[2]{},words[2]{},blocks[2]{};
    visit(argv[1],cin,[&](const Header &h){
        for(int variant=0;variant<2;variant++){
            for(int i=0;i<int(h.t.size());i++)if(!h.t[i].lut.empty()){
                auto &l=h.t[i].lengths;
                Y lens(l.begin(),l.end());
                codes[i].set(lens.data(),l.size());
                compiler->match(codes[i],variant);
                compiler->make(codes[i],books[i],dict[i]);
                bytes[variant]+=dict[i].n*2048+3*256+4;
            }
            vector<act::Transfer> tx(h.size()+1);
            vector<act::Cut> end(h.size()+1);
            vector<act::P> ranges;
            for(auto [a,n]:coalesce(h))ranges.push_back(((n/50)<<8)|a);
            Y out(h.size()+64);
            auto r=act::scan(h.data.v.data(),h.start,codes,books.get(),dict.get(),ranges.data(),ranges.size(),tx.data(),end.data());
            assert(r.words==h.size()&&r.pos==h.end);
            int n=act::recover(dict.get(),tx.data(),end.data(),r.jobs,out.data());
            assert(n==h.size()&&equal(out.begin(),out.begin()+n,h.symbol.begin()));
            packets[variant]+=r.packets;
            cuts[variant]+=r.jobs;words[variant]+=n;blocks[variant]++;
        }
    });
    for(int i=0;i<2;i++)cout<<i<<" blocks "<<blocks[i]<<" words "<<words[i]<<" packets "<<packets[i]<<" cuts "<<cuts[i]
        <<" receipts "<<16*packets[i]+8*cuts[i]<<" dictionary "<<bytes[i]<<'\n';
}
