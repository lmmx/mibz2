#include "place.hpp"
using namespace address;
using diag::Bytes;

struct Fuzz {
    Input x;
    Book& b=x.book;
    mt19937 rng;
    vector<Bytes> words;
    int below(int n) {return rng()%n;}
    explicit Fuzz(int seed):rng(seed),words(257){
        for(int i=1;i<=256;i++)words[i].push_back(i-1);
        for(int i=0;i<16;i++){
            int a=below(256),n=(i<8?0:below(25));
            x.edit.push_back({a,n});
            words.emplace_back(n,a);
            b.r.push_back({{-1,1,unit+n},{}});
        }
        assert(int(b.r.size())==x.first());
    }
    int label(int first){
        int i=0;
        if(first>x.first()&&below(4))i=x.first()+below(first-x.first());
        if(i&&input_length(b.length(i))<10000)return i;
        return below(3)?257+below(16):1+below(256);
    }
    void stage(int n,int lim,int shape){
        int a=b.a.size(),z=b.r.size();
        for(int i=0;i<n;i++){
            auto edge=[&](){
                if(!shape)return a+(i+1)%n;
                if(shape==1)return i+1<n?a+i+1:-1;
                return a+below(n);
            };
            b.a.push_back({label(z),edge(),edge()});
        }
        for(int j=0;j<n+1;j++){
            Bytes w;
            auto part=[&](bool down){
                if(!down&&!below(4))return Path{};
                Path p={a+below(n),0,0};
                int count=1+below(lim),y=p.start;
                vector<int> ids;
                for(int k=0;k<count&&y>=0;k++){
                    Tag g=b.a[y];
                    if(k&&input_length(p.len+b.length(g.word))>25000)break;
                    ids.push_back(g.word);p.len+=b.length(g.word);++p.count;
                    y=down?g.next:g.prev;
                }
                if(down)reverse(ids.begin(),ids.end());
                for(int i:ids)w.insert(w.end(),words[i].begin(),words[i].end());
                return p;
            };
            Path d=part(true);
            auto size=w.size();
            auto u=part(false);
            rotate(w.begin(),w.begin()+size,w.end());
            int h=b.name(d,u);
            if(h==int(words.size()))words.push_back(std::move(w));
            else assert(w==words[h]);
        }
        b.stages.push_back({a,n,z,int(b.r.size())});
    }
    Tally test(){
        int m=3+below(40);Bytes oracle;
        x.mark=0;
        for(int j=0;j<m;j++){
            int h=257+below(int(b.r.size())-257);
            x.raw+=input_length(b.length(h));
            x.final+=output_length(b.length(h));
            x.terminal.push_back(j);
            x.reports.push_back({j,(j+1)%m,1,h});
        }
        for(int i=m;i--;){
            auto& w=words[x.reports[i].label];
            oracle.insert(oracle.end(),w.begin(),w.end());
        }
        Writer<true> v(x);
        bool ok=v.run();
        assert(ok&&oracle==v.out);
        return v.b;
    }
};
int main(int argc,char**argv){
    int n=argc>1?stoi(argv[1]):12000;
    long long cycles=0,longs=0,split=0,bytes=0,exposed=0,req=0,empty=0;
    for(int j=0;j<n;j++){
        Fuzz f(51744+j);
        int h=1+f.below(5);
        for(int i=0;i<h;i++){
            int m=1+f.below(24);int steps=f.below(2)?m:3*m+1;
            f.stage(m,steps,f.below(4));
        }
        auto b=f.test();cycles+=b.cycles;longs+=b.ring;split+=b.split;
        bytes+=f.x.final;exposed+=b.seen;req+=b.requested;empty+=b.zero;
    }
    cout<<n<<" random grammars, "<<bytes<<" bytes, "<<req<<" steps, "<<exposed<<" sent, "<<empty<<" empty roots, "<<cycles<<" cycles, "<<longs<<" long seeds, "<<split<<" splits\n";
}
