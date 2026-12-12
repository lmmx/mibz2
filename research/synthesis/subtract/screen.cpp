#include "../couples/tiny.hpp"
using namespace adjacent;
struct Item{int s,x,w;};
struct Body {
    int m,root;
    vector<Item> items;
    vector<int> a,q;
    Body(const Data& d):m(d.m),root(d.mark),a(m),q(m){
        std::array<int,257> c{};
        for(auto b:d.letters)c[b+1]++;
        std::partial_sum(c.begin(),c.end(),c.begin());
        vector<int> v(m),seen(m);
        for(int x=0;x<m;x++)v[c[d.letters[x]]++]=x;
        int t=0;
        for(auto b:d.bands){
            for(int s=b.source;t<b.end;t++,s++){
                int x=v[t];
                assert(!seen[s]++);
                a[s]=b.code;q[s]=x;
                assert(d.dict[b.code].back()==d.letters[x]);
                items.push_back({s,x,b.code});
            }
        }
        assert(t==m);
    }
};
constexpr U BASE=2048;
struct Result {
    int count=0,reads=0,equal=0,forward=0,all=0,ineligible=0;
    long long lines=0;
};
struct Rules {
    int first,last;
    U cut(int a)const{return U(a);}
    U base(int a)const{return BASE+U(a)*(a-1)/2;}
    bool choose(int a)const{return first<=a&&a<last;}
};
struct Pair {
    vector<U> jump;
    int bits;U mask;
    Result k;
    Pair(const Body& b,Rules r):jump(b.m,~0u){
        bits=std::max(1,32-__builtin_clz(unsigned(std::max(b.m-1,1))));
        mask=(1u<<bits)-1;
        assert(bits<=18);
        int old=-1;
        for(auto [s,x,w]:b.items){
            U e=U(x)|(U(w)<<bits);
            if(r.choose(w)){
                assert(r.base(w)+r.cut(w)<(1u<<(32-bits)));
                k.reads++;k.lines+=(old!=x/16);old=x/16;
                U z=jump[x];
                k.equal+=b.a[x]==w;
                k.forward+=b.a[x]<w;
                if(z<(r.cut(w)<<bits)&&x!=b.root){
                    e=z+(r.base(w)<<bits);
                    k.count++;
                }
            }
            jump[s]=e;
        }
        for(auto [s,x,w]:b.items){
            if(x!=b.root&&w<256&&b.a[x]<256){
                k.all++;
            }else k.ineligible++;
            (void)s;
        }
    }
    void verify(const Body& b)const{
        vector<int> incoming(b.m),hit(b.m);
        int n=0;
        for(int s=0;s<b.m;s++){
            U id=jump[s]>>bits;int t=jump[s]&mask;
            if(id<BASE){assert(t==b.q[s]&&int(id)==b.a[s]);}
            else{
                int x=b.q[s];
                assert(x!=b.root&&t==b.q[x]&&b.a[x]<b.a[s]);
                assert((jump[x]>>bits)==U(b.a[x]));
                assert(id==Rules{}.base(b.a[s])+b.a[x]);
                assert(!hit[x]++);n++;
            }
        }
        assert(n==k.count&&!hit[b.root]);
        for(int i=0;i<b.m;i++)if(!hit[i])incoming[jump[i]&mask]++;
        for(int i=0;i<b.m;i++)assert(incoming[i]+hit[i]==1);
    }
    Bytes decode(const Data& d,const Body& b)const{
        static const auto pairs=[]{
            std::array<std::array<Byte,2>,8128> p{};
            for(int a=1;a<128;a++)for(int c=0;c<a;c++)
                p[Rules{}.base(a)-BASE+c]={Byte(a),Byte(c)};
            return p;
        }();
        Bytes raw;
        int s=b.root,hops=0;
        do{
            U w=jump[s]>>bits;hops++;
            if(w>=BASE){
                auto pair=pairs.at(w-BASE);
                raw.push_back(pair[0]);raw.push_back(pair[1]);
            }else raw.insert(raw.end(),d.dict[w].begin(),d.dict[w].end());
            s=jump[s]&mask;
        }while(s!=b.root&&hops<=b.m);
        assert(hops+k.count==b.m&&int(raw.size())==d.n);
        int a=-1,l=0;Bytes ans;
        for(int c:raw){
            if(l==4){
                ans.insert(ans.end(),c,a);l=0;
            }else{
                l=c==a?l+1:1;a=c;ans.push_back(c);
            }
        }
        assert(l!=4);
        return ans;
    }
};
// Upper bounds. In each increasing wire step, appending the right
// aggregate never costs more than its one finished edge. With unlimited
// labels it can be prepended wholesale.
std::array<long long,9> cap(const Body& b,const Data& d){
    vector<int> label(b.m,-1),depth(b.m),size(b.m),is(b.m);
    long long all=0,lit=0,multi=0,longs=0,shorts=0,pairs=0,max=0,attempts=0;
    for(auto [s,x,a]:b.items){
        bool ord=label[x]>=0&&x!=b.root;
        label[s]=a;depth[s]=1+(ord?depth[x]:0);size[s]=d.dict[a].size()+(ord?size[x]:0);
        is[s]=a<256&&(!ord||is[x]);
        max=std::max(max,(long long)depth[s]);
        all+=ord;
        lit+=ord&&is[s];
        multi+=depth[s]>=3;
        longs+=ord&&size[s]>16;
        shorts+=ord&&size[s]<=16;
        pairs+=ord&&a<256&&label[x]<256;
        attempts+=a<256;
    }
    // Maximum disjoint literal pairs in unconstrained prefix order.
    int s=b.root;int two=0;bool left=false;int m=0;
    do {
        bool ok=b.a[s]<256;
        if(left&&ok){two++;left=false;}else left=ok;
        s=b.q[s];m++;
    }while(s!=b.root&&m<=b.m);
    assert(m==b.m);
    return {all,lit,multi,longs,shorts,pairs,max,attempts,two};
}
int main(int ac,char**av){
    if(ac==1){
        tiny([](const Data&d,Colour,int,bool){
            Body b(d);
            for(auto r:{Rules{0,128},Rules{4,18}})Pair(b,r).verify(b);
        });return 0;
    }
    assert(ac==3);
    std::cout<<"id,m,n,base,dir,full_lit,triples,over16,short,directed,deep,literals,max_pairs,adjacent,low,high,asked,lines,smaller,equal,skipped\n";
    for(int i=0;i<431;i++){
        auto hash=key(av[1],i);
        if(!std::filesystem::exists(std::string(av[2])+"/"+std::to_string(hash)+".bands"))continue;
        Data d=Data::load(av[2],hash);
        Body b(d);
        assert(d.dict.size()<=BASE);
        auto values=cap(b,d);auto gold=file(stem(av[1],i)+".block");
        for(auto r:{Rules{0,128},Rules{48,58},Rules{48,71},Rules{48,91},Rules{58,128},Rules{64,128},Rules{80,128}}){
            Pair a(b,r);
            a.verify(b);auto& k=a.k;
            auto check=a.decode(d,b);
            assert(check.size()+4==gold.size()&&std::equal(check.begin(),check.end(),gold.begin()+4)&&crc(check)==hash);
            std::cout<<i<<","<<d.m<<","<<d.n<<","<<d.dict.size();
            for(auto v:values)std::cout<<","<<v;
            std::cout<<","<<k.all<<","<<r.first<<","<<r.last<<","<<k.reads<<","<<k.lines<<","<<k.forward<<","<<k.equal<<","<<k.count<<"\n";
        }
    }
}
