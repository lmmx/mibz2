#include "prediction.hpp"
#include "reset.hpp"
#include <chrono>
#include <fstream>
#include <iostream>
using namespace std;
using namespace predict;
static u read32(istream&in){
    u w;in.read((char*)&w,4);assert(in);return w;
}
using Clock=chrono::steady_clock;
uint64_t interval(Clock::time_point t){
    return chrono::duration_cast<chrono::nanoseconds>(Clock::now()-t).count();
}
void check(const Prediction&p,const Spelling&s,const V<u>&probes){
    reset::Route rt(p.b);
    V<Bytes> words;
    for(auto&e:p.g.arc){
        words.emplace_back();
        p.b.emit_lf(e.word,words.back());
    }
    u traversed=0;
    V<bool> touched(p.g.mass);
    auto identify=[&](Cell c){
        return p.first[c.label]==none?none:p.first[c.label]+c.next-p.g.arc[c.label].slot;
    };
    for(u i=0;i<p.g.mass;i++){
        u id=identify(rt.table[i]);
        if(id==none)continue;
        auto cur=i;u position=0;
        auto first=s.base[rt.table[i].label];
        do{
            auto c=rt.table[cur];
            assert(!touched[cur]);touched[cur]=true;
            const auto&w=words[c.label];
            assert(position+w.size()<=s.len[id]);
            assert(!memcmp(s.lf.data()+first+position,w.data(),w.size()));
            position+=w.size();
            ++traversed;cur=c.next;
            if(!probes.empty())assert(probes[cur]==id);
        }while(identify(rt.table[cur])==none);
        assert(s.next[id]==identify(rt.table[cur]));
        assert(position==s.len[id]);
    }
    assert(traversed==p.g.mass);
}
struct Mark{
    Position p;
    u at=none,ord=0;
    Mark(const Builder&b,u m):p{m,0}{
        for(u i=0;i<b.k;i++)p=b.move_mark(i,p);
        for(u i=0;i<b.g.node.size();++i){
            auto&x=b.g.node[i];
            if(x.lo<=p.row&&p.row<x.hi){at=i;ord=p.row-x.lo;break;}
        }
    }
};
uint64_t marks=0;
void audit(const Builder&b,u block,u mark,const Bytes&ans,const branch::Truth* t){
    auto time=Clock::now();
    Prediction z(b);auto build=interval(time);
    Mark q(b,mark);
    u l=none,r=none;
    time=Clock::now();
    auto a=z.scan(!block,q.at,q.ord,&l);
    auto w=interval(time);
    time=Clock::now();
    auto y=z.unrank(!block,q.at,q.ord,&r);
    auto unrank=interval(time);
    assert(a.next==y.next&&l==r&&a.probe==y.probe);
    time=Clock::now();
    Spelling s(z,a.next);
    auto spell=interval(time);
    check(z,s,a.probe);
    if(!block){
        for(u i=0;i<b.n;i++){
            Mark p(b,i);
            u id=p.at==none?none:a.probe[z.g.node[p.at].base+p.ord];
            assert(s.answer(p.p,p.at,id)==t->answer(i));marks++;
        }
    }else{
        time=Clock::now();
        auto out=s.answer(q.p,q.at,l);auto follow=interval(time);
        assert(out==ans);
        size_t meta=4*(z.def.size()+z.dest.size()+z.depth.size()+z.first.size())+sizeof(Band)*z.bands.size()+sizeof(Drop)*z.code.size()+sizeof(Stanza)*z.action.size();
        cout<<block<<'\t'<<b.k<<'\t'<<b.n<<'\t'<<b.g.mass<<'\t'<<b.g.node.size()<<'\t'<<b.g.arc.size()<<'\t'<<z.events<<'\t'<<z.tax<<'\t'<<z.cycles<<'\t'<<z.bands.size()<<'\t'<<z.code.size()<<'\t'<<z.peak<<'\t'<<z.longest<<'\t'<<s.full<<'\t'<<s.lf.size()<<'\t'<<s.longest<<'\t'<<s.chunk<<'\t'<<s.frozen<<'\t'<<a.copied<<'\t'<<meta<<'\t'<<build<<'\t'<<w<<'\t'<<unrank<<'\t'<<spell<<'\t'<<follow<<'\n';
    }
}
void tiny(u sigma,u end){
    for(u n=1,max=sigma;n<=end;++n,max*=sigma)for(u j=0;j<max;++j){
        V<u> input;u x=j;
        for(u i=0;i<n;i++){
            byte_t a=x%sigma;x/=sigma;
            if(input.size()&&byte_t(input.back())==a)input.back()+=256;
            else input.push_back(256+a);
        }
        Builder b(input);Truth t(input,false);
        for(u k=0;k<=32;k++){
            if(k)b.advance();
            audit(b,0,0,{},&t);
        }
    }
}
int main(int argc,char**argv){
    tiny(2,10);tiny(3,7);
    cerr<<marks<<" marked answers, all digits and lifts\n";
    if(argc==1)return 0;
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);assert(in&&ref);
    u block=0;
    cout<<"block\tk\tn\tm\tv\tarcs\th\ttax\tcycles\tbands\tdrops\tpeak\tdepth\tfull\ttrimmed\tlongest\tchunks\tfrozen\tcopied\tmeta\tform_ns\tstack_ns\tbit_ns\tspell_ns\tfollow_ns\n";
    while(in.peek()!=EOF){
        ++block;u r=read32(in);
        V<u>input(r);
        in.read((char*)input.data(),4*r);assert(in);
        Builder b(input);
        u mark=read32(ref);Bytes ans(b.n);
        ref.read((char*)ans.data(),b.n);assert(ref);
        for(u k:{0,1,2,3,4,6,8,12,16,18,24,28,32}){
            while(b.k<k)b.advance();
            audit(b,block,mark,ans,nullptr);
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&ref.peek()==EOF);
    cerr<<block<<" blocks, event coding and every contracted step checked\n";
}
