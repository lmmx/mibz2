#include "ragged.hpp"
#include "switches.hpp"
#include "ingress.hpp"
#include "toll.hpp"
#include <chrono>
namespace experiment{
using namespace ragged;
using namespace switches;
using Clock=std::chrono::steady_clock;
wide ns(Clock::time_point a,Clock::time_point b){
    return std::chrono::duration_cast<std::chrono::nanoseconds>(b-a).count();
}
struct Pack{
    struct View{u pos,len;};
    Bytes loan;V<View> logical;V<u> ends,ids;
    u crc=0,count=0,early=0,volume=0;
    void verify(const Bytes&truth,u expected){
        crc=expected;count=truth.size();u at=0;
        assert(loan.size()==count&&logical.size()==ids.size()&&ends.size()==ids.size()+1&&ends.front()==0);
        Bytes seen(ids.size(),0);
        for(u i=0;i<logical.size();i++){
            u j=ids[i];auto t=logical[i];
            assert(!seen[j]&&t.pos==ends[j]&&t.pos+t.len==ends[j+1]);seen[j]=1;
            assert(std::equal(loan.begin()+t.pos,loan.begin()+t.pos+t.len,truth.begin()+at));
            at+=t.len;
        }
        assert(at==count&&ends.back()==count);
        loan.resize(count+15,0);
    }
    void whole(const Lap&l,u expected){
        loan=l.decoded;logical={{0,u(loan.size())}};ids={0};ends={0,u(loan.size())};
        verify(l.decoded,expected);
    }
    void blind(const Lap&l,const Render&r,const Bytes&side,u expected){
        loan=r.loan;ends={0};
        for(auto&v:r.slices)ends.push_back(v.stop);
        u slot=0;
        for(u i=0;i<r.root.size();i++){
            u k=r.root[slot];const auto&v=r.slices[k];
            logical.push_back({v.start,v.stop-v.start});ids.push_back(k);
            slot=v.next;
            if(slot&&side[(slot-1)/2])slot=((slot-1)^1)+1;
        }
        assert(slot==0);
        verify(l.decoded,expected);
    }
    void priority(const Block&z,const Lap&l,const Bytes&selected,bool trim){
        struct Part{u x,first,last;};
        V<Part> parts;
        V<u> row(z.n+1),edits;
        for(u x=0;x<z.n;x++)row[l.when[x]]=x;
        auto position=[&](u at){return at==z.n?u(l.decoded.size()):l.before[row[at]];};
        for(u i=0;i<z.n;){
            u j=i+1;
            while(j<z.n&&j<i+4&&l.raw[j]==l.raw[i])j++;
            if(j==i+4){assert(j<z.n);edits.push_back(j++);}
            i=j;
        }
        auto crossing=[&](u k){
            auto it=std::lower_bound(edits.begin(),edits.end(),k);
            return it!=edits.end()&&*it-k<4?*it:inf;
        };
        u gap=0;
        for(u k=1,lo=0;k<=z.n;k++){
            if(k<z.n&&selected[row[k]])continue;
            if(k-lo>=32){
                u a=lo,b=k;
                if(trim){
                    u x=crossing(a),y=crossing(b);
                    if(x!=inf)a=x+1;
                    if(y!=inf)b=y-4;
                }
                if(b-a>=32){
                    if(gap<a)parts.push_back({0,position(gap),position(a)});
                    parts.push_back({row[a]+1,position(a),position(b)});
                    early++;volume+=position(b)-position(a);gap=b;
                }
            }
            lo=k;
        }
        if(gap<z.n)parts.push_back({0,position(gap),position(z.n)});
        V<u> perm(parts.size());std::iota(perm.begin(),perm.end(),0u);
        std::stable_sort(perm.begin(),perm.end(),[&](u i,u j){return parts[i].x>parts[j].x;});
        logical.resize(parts.size());ids.resize(parts.size());ends.push_back(0);
        loan.reserve(z.n+15);
        for(u k=0;k<perm.size();k++){
            u j=perm[k];auto p=parts[j];
            logical[j]={u(loan.size()),p.last-p.first};ids[j]=k;
            loan.insert(loan.end(),l.decoded.begin()+p.first,l.decoded.begin()+p.last);ends.push_back(loan.size());
        }
        verify(l.decoded,z.crc);
    }
    wide fold()const{
        wide sum=0,value=0;u fill=0;
        for(auto q:logical){
            const b*p=loan.data()+q.pos;u n=q.len;
            auto take=[&](){
                value|=wide(*p++)<<(8*fill);--n;
                if(++fill==8){sum+=value;value=0;fill=0;}
            };
            while(fill&&n)take();
            while(n>=8){wide x;std::memcpy(&x,p,8);p+=8;n-=8;sum+=x;}
            while(n)take();
        }
        for(;fill;fill--){sum+=b(value);value>>=8;}
        return sum;
    }
};
struct State{Poly data;};
struct Time{
    wide elapsed=0,verify=0,stored=0,fold=0,sum=0;
    template<int Mode>void measure(const Pack&p,V<State>&cache){
        const auto*data=p.loan.data();
        auto t=Clock::now();
        u expected;
        if constexpr(Mode==0){
            u v=~0u;
            for(auto q:p.logical)v=sliced.apply(v,data+q.pos,q.len);
            expected=~v;
        }else if constexpr(Mode==1){
            Line v(tab.start);
            for(auto q:p.logical)v.add(data+q.pos,q.len);
            expected=~finish(v.state);
        }else if constexpr(Mode==2){
            Four v(tab.start);
            for(auto q:p.logical)v.add(data+q.pos,q.len);
            expected=~finish(v.close());
        }else if constexpr(Mode==3){
            Poly v=tab.start;
            for(auto q:p.logical)v=plus(shift(v,q.len),residue(data+q.pos,q.len));
            expected=~finish(v);
        }else{
            // The first loop does not access order. Retain capacity across blocks.
            u size=p.ends.size()-1;
            if(cache.size()<size)cache.resize(size);
            for(u j=0;j<size;j++){
                u a=p.ends[j],n=p.ends[j+1]-a;
                cache[j].data=residue(data+a,n);
            }
            stored+=ns(t,Clock::now());
            Poly v=tab.start;
            for(u j=0;j<size;j++)
                v=plus(shift(v,p.logical[j].len),cache[p.ids[j]].data);
            expected=~finish(v);
        }
        assert(expected==p.crc);
        auto a=Clock::now();
        sum+=p.fold();
        auto b=Clock::now();
        elapsed+=ns(t,b);verify+=ns(t,a);fold+=ns(a,b);
    }
};
struct Panel{
    V<Pack> blocks;
    wide sum=0;
    void profile(const char*kind){
        wide bytes=0,pieces=0,short_calls=0,guards=0,labels=0,rank=0,look=0,
             chunks=0,whole=0,finals=0,partials=0,acl=0,ords=0,kept=0;
        u max=0;
        for(auto&p:blocks){
            bytes+=p.count;pieces+=p.logical.size();guards+=15;
            max=std::max(max,u(p.logical.size()));sum+=p.fold();
            labels+=p.logical.size()*8;rank+=4*(p.ends.size()+p.ids.size());
            whole+=(p.count+15)/16;finals++;ords+=p.early;kept+=p.volume;
            for(auto q:p.logical){
                u n=q.len;
                short_calls+=n<128;
                look+=n<128?n:64+n%64;
                chunks+=(n+15)/16;partials+=n%16!=0;
                acl+=n<128?0:8*(n/64-1);
            }
        }
        std::cerr<<kind;
        for(wide v:{bytes,pieces,short_calls,wide(max),ords,kept,guards,labels,rank,look,whole,
                   chunks,partials,acl,2*chunks+4*finals,2*chunks+10*finals,sum*4})std::cerr<<' '<<v;
        std::cerr<<'\n';
        assert(bytes==209700196);
    }
};
struct Work{
    static constexpr const char*kinds[]={"whole","blind","other","priority","trim"};
    static constexpr const char*names[]={"finish","serial","ragged","local","deferred"};
    Panel panel[5];V<State> cache;
    void add(const Block&z,const Lap&l,const Bytes&alt){
        panel[0].blocks.emplace_back().whole(l,z.crc);
        Hidden h,k;Render r;
        auto side=h.project(z,z.symbol,96,false);
        Cursor c{alt,z.start};assert(c.marker());Block v;v.parse(c);Lap a;a.trace(v);
        auto other=k.project(v,v.symbol,96,false);assert(k.known==h.known&&k.pairs==h.pairs);
        r.make(z.used,z.p,h.known,h.pairs);
        panel[1].blocks.emplace_back().blind(l,r,side,z.crc);
        panel[2].blocks.emplace_back().blind(a,r,other,z.crc);
        ingress::Partition plan;plan.make(z,ingress::Partition::N);
        Bytes active(z.n);
        toll::Layout::codes(z,[&](u x,u w,u j){
            if(plan.early[j/50])std::fill(active.begin()+x,active.begin()+x+w,1);
        });
        for(u shape=3;shape<5;shape++)panel[shape].blocks.emplace_back().priority(z,l,active,shape==4);
    }
    void run(u rounds){
        std::cerr<<"shape bytes pieces short max early mass guard schedule rank lookups whole chunks partial old_clmul serial_clmul ragged_clmul fold4\n";
        for(u i=0;i<5;i++){
            panel[i].profile(kinds[i]);
            assert(panel[i].sum*4==(i==2?12245547841548739912ULL:2207528678264994632ULL));
        }
        std::cout<<"round\tshape\tpos\tmode\tcrc_ns\tprovisional_ns\tbind_ns\tfold_ns\ttotal_ns\tscratch\n";
        for(u r=0;r<=rounds;r++)for(u shape=0;shape<5;shape++)for(u k=0;k<5;k++){
            u id=(shape+r)%5;auto&p=panel[id];u i=(r+2*k+id)%5;
            Time clocks;
            for(auto&b:p.blocks)switch(i){
                case 0:clocks.measure<0>(b,cache);break;
                case 1:clocks.measure<1>(b,cache);break;
                case 2:clocks.measure<2>(b,cache);break;
                case 3:clocks.measure<3>(b,cache);break;
                case 4:clocks.measure<4>(b,cache);break;
            }
            assert(p.sum==clocks.sum&&clocks.elapsed==clocks.verify+clocks.fold);
            std::cout<<r<<'\t'<<kinds[id]<<'\t'<<k<<'\t'<<names[i];
            for(auto t:{clocks.verify,clocks.stored,clocks.verify-clocks.stored,clocks.fold,clocks.elapsed,
                       wide(i==4?cache.capacity()*sizeof(State):0)})std::cout<<'\t'<<t;
            std::cout<<'\n';std::cout.flush();
        }
    }
};
}
#ifndef RAGGED_NO_MAIN
int main(int argc,char**argv){
    using namespace experiment;
    assert(argc==4);Work w;
    std::ifstream f(argv[2],std::ios::binary);assert(f);
    Bytes alt((std::istreambuf_iterator<char>(f)),{});
    each(argv[1],[&](u,const Block&z,const Lap&l,const Bytes&){w.add(z,l,alt);});
    w.run(std::stoul(argv[3]));
}
#endif
