#include "../slice/consume.hpp"
#include <numeric>
using namespace slicer;
int main(int argc,char**argv){
    if(argc<2)return 1;
    std::cout<<"id,n,atoms,joins,bytes,longs,longBytes,fronts,tails,both,small,largest,words,spelling,hot,labels,ref2\n";
    for(int i=0;i<(argc>2?std::atoi(argv[2]):431);++i){
        auto p=stem(argv[1],i);auto u=suffix::ColumnWord::source(anonq::Tape::load(p));
        Section s(u,predict::Plan(u,-16).take);
        Tile t;Init v(s.w,false);v.build(t,s.w,u.n);assert(t.run(u.n));
        std::vector<int> freq(t.book.v.size());
        Len bytes=0,lt=0,front=0,tail=0,both=0,small=0,biggest=0,spell=0,marked=0;
        int cnt=0,won=0,used=0;
        for(int j=257;j<int(t.book.v.size());++j){
            auto c=t.book.v[j];bytes+=c.length;
            ++freq[c.a];++freq[c.b];
            if(c.length>=16){lt+=c.length;++cnt;}
            if(c.a==j-1)front+=t.book.len(c.a);
            if(c.b==j-1)tail+=t.book.len(c.b);
            if(t.book.len(c.a)<=16&&t.book.len(c.b)<=16)++both;
            small+=std::min(t.book.len(c.a),t.book.len(c.b));
            biggest=std::max(biggest,c.length);
        }
        int roots=0;
        for(auto x:t.paths)if(x.word){++roots;spell+=x.len;++freq[x.word];assert(!x.l&&x.len==t.book.len(x.word));}
        for(int j=257;j<int(t.book.v.size());++j){
            assert(freq[j]);
            if(freq[j]>=2){++won;marked+=t.book.len(j);used+=freq[j]-1;}
        }
        std::cout<<i<<','<<u.n<<','<<s.w.size()<<','<<t.book.v.size()-257<<','<<bytes<<','<<cnt<<','<<lt<<','<<front<<','<<tail<<','<<both<<','<<small<<','<<biggest<<','<<roots<<','<<spell<<','<<won<<','<<marked<<','<<used<<'\n';
    }
}
