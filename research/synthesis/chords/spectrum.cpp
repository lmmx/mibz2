#include "verify.hpp"
#include "../obstruction/chain.hpp"
#include <random>
using namespace chords;
struct Gaps {
    // Each entry holds the slot immediately after a gap.
    // Only the checker ever stores these positions.
    vector<int> list,base;
    vector<char> adjacent;
    int n=0,paths=0;
    long long bits=0;
    int peak=0;
    explicit Gaps(const Net& a){
        Table t(a);
        vector<char> child(a.n,false);
        for(int j=0;j<a.order();j++){
            int b=t.base[j];
            for(int i=b+1;i<b+a.v[j].w;i++)
                if(t.owner[i-1]==t.owner[i])child[t.to[i]]=true;
        }
        for(int j=0;j<a.order();j++){
            int b=t.base[j];
            for(int i=b+1;i<b+a.v[j].w;i++)if(!child[i]){
                base.push_back(list.size());
                for(int k=i;;k=t.to[k]){
                    list.push_back(k);
                    if(t.owner[k-1]!=t.owner[k])break;
                }
                int m=int(list.size())-base.back();
                bits+=32-__builtin_clz(m);peak=std::max(peak,m);
            }
        }
        assert(int(list.size())==a.n-a.order()&&int(base.size())==a.size()-a.order());
        paths=base.size();n=list.size();base.push_back(n);
    }
    vector<int> before;
    long long check(const Tree& t,const Net& a,bool first){
        Table f(t.g),h(a);
        vector<int> next,at;vector<char> near;
        if(first){
            before.resize(base.size()-1);
            for(int j=0;j<int(before.size());j++)before[j]=base[j+1]-base[j];
        }
        int r=0;
        for(int j=0;j<int(base.size())-1;j++){
            at.push_back(next.size());
            int prior=-2;
            for(int v=base[j];v+1<base[j+1];v++){
                int i=list[v],u=f.owner[i];
                assert(u==f.owner[i-1]&&f.to[i]==list[v+1]);
                if(t.p.state[u]!=EXTERIOR)continue;
                int y=h.base[t.index[u]]+f.to[i]-f.start[u];
                assert(y>h.base[t.index[u]]&&y<h.base[t.index[u]]+a.v[t.index[u]].w);
                if(prior>=0){
                    int x=next.back();assert(h.owner[x]==h.owner[x-1]&&h.to[x]==y);
                    if(!first&&v==prior+1)assert(!adjacent[v]);
                }
                next.push_back(y);near.push_back(v==prior+1);prior=v;
            }
            if(prior>=0){
                int x=next.back();assert(h.owner[x]!=h.owner[x-1]);++r;
            }
            if(!first)assert(2*(int(next.size())-at.back())<=before[j]);
        }
        at.push_back(next.size());
        assert(int(next.size())==a.n-a.order()&&r==a.size()-a.order());
        auto cost=list.size();
        base.swap(at);list.swap(next);adjacent.swap(near);
        return cost;
    }
};
int trials=0,passes=0,full=0,declined=0;
long long gaps=0,total=0,allowance=0;
void test(const Column& c,int id=-1,const Bytes& ref={}){
    Net a;a.load(c);Words w;
    ++trials;
    if(Table(a).period()!=c.n){++declined;return;}
    ++full;
    int v=a.order(),m=a.size();Gaps z(a);
    int round=0,limit=-1;
    long long turns=0,work=0,loops=0,sel=0,aliases=0,first=0,second=1,rings=0,excess=0,arcs=0;
    while(a.n>1){
        Choice p(a);
        bool odd=round%2;
        bool ok=odd?p.aliases(limit):p.run(1);
        assert(ok);
        ++round;++passes;
        work+=a.order();arcs+=a.size();excess+=a.size()-a.order();
        assert(p.b.keep==std::max(1,a.size()-a.order()));
        limit=w.names.size();
        Tree t(p,w);t.run();Resolve u(t);
        ok=u.run();assert(ok);
        if(c.n<4000||id==2)assert(same(t,u.out));
        Split s;assert(s.arrange(u.out,false));rings+=s.rings;
        gaps+=z.check(t,u.out,!odd);
        auto& b=p.b;
        if(odd)aliases+=b.seed;else sel+=b.seed;
        loops+=b.loops;turns+=b.folded;
        if(round==1)first=u.out.n;
        if(round==2)second=u.out.n;
        a=std::move(u.out);
    }
    assert(excess<=2*z.bits);
    assert(work<=v+2*z.bits&&arcs<=v+4*z.bits);
    total+=work;allowance+=v+2*z.bits;
    auto y=final_word(a,w,c.n);
    assert(int(y.size())==c.n);
    auto out=parse(y);
    if(id>=0){
        assert(out&&out->size()+4==ref.size()&&std::equal(out->begin(),out->end(),ref.begin()+4)&&crc(*out)==c.crc);
    }else assert(out==Dense(c).scalar(c.primary));
    if(id!=-1)std::cout<<id<<','<<c.n<<','<<v<<','<<m<<','<<z.paths<<','<<z.peak<<','<<z.bits<<','<<round<<','<<work<<','<<arcs<<','<<excess<<','<<sel<<','<<aliases<<','<<first<<','<<second<<','<<loops<<','<<turns<<','<<rings<<','<<w.names.size()-257<<'\n';
}
int main(int argc,char**argv){
    if(argc>1){
        std::cout<<"block,n,v,e,paths,peak,bits,passes,work,arcs,excess,seed,direct,retained,second,loops,turns,rings,names\n";
        for(int i=0;i<(argc>2?std::atoi(argv[2]):431);i++){
            auto s=stem(argv[1],i);auto c=read(s);auto u=file(s+".block");
            test(c,i,u);
        }
        assert(!declined);
    }else{
        synthetic([](const Column& c){test(c);});
        std::mt19937 r(77141);
        for(int j=0;j<4000;j++){
            Bytes b;for(int k=1+r()%70;k;k--)b.insert(b.end(),1+r()%12,Byte(r()%6));
            test(encode(b));
        }
        for(auto [a,k,m]:vector<std::tuple<int,int,int>>{{5,5,5},{5,65,65},{5,1025,1025},{73,730,1230}}){
            forced::Chain s(a,k,m);test(from(s.l,0));
        }
        for(int n:{15,101,127,900000}){
            Bytes l(n);l[0]=1;test(from(l,0));
        }
    }
    std::cerr<<trials<<" tested "<<full<<" full "<<passes<<" passes "<<gaps<<" gap checks "<<total<<" vertices / "<<allowance<<" bound\n";
}
