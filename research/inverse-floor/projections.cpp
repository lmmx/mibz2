#include "project.hpp"
#include <fstream>
#include <chrono>
using namespace std;
using namespace chains;
using Clock=chrono::steady_clock;
uint64_t checked=0,probed=0,frozen=0,advanced=0;
uint64_t age(Clock::time_point start){return chrono::duration_cast<chrono::nanoseconds>(Clock::now()-start).count();}
static u read32(istream&in){u q;in.read((char*)&q,4);assert(in);return q;}
void validate(const V<u>&row,const Marks&h,const Net&g,const Truth&t){
    V<bool> retained(t.h.size());
    for(auto i:row){assert(!retained[i]);retained[i]=true;}
    for(u i=0;i<h.pin.size();i++){
        ++checked;
        auto p=h.pin[i];
        u x=h.row[i];
        for(u j=0;j<p.shift;j++){
            assert(!retained[x]);x=t.h[x];
        }
        assert(x==row[g.v[p.at].base+p.pos]);
    }
}
void audit(u block,const Builder&b,const Truth&t,const V<u>&ticks,u primary,const Bytes&truth,uint64_t clock){
    auto time=Clock::now();
    Marks h(b,ticks);
    auto initial=age(time);
    for(u i=0;i<h.frozen.size();i++){
        ++frozen;
        auto q=h.ring[i];u x=h.frozen[i];
        for(u j=0;j<q.shift;j++)x=t.h[x];
        assert(x==q.row);
        bool known=false;
        for(auto&z:b.circuits)if(z.root<=q.row&&q.row<z.root+z.width){
            assert(!known);known=true;
            assert(q.shift<z.period);
        }
        assert(known);
    }
    V<u> rows;
    for(auto&v:b.g.node)for(u j=v.lo;j<v.hi;j++)rows.push_back(j);
    Net g(b);Pin p=pin(b,primary);
    validate(rows,h,g,t);
    uint64_t build=0;u used=0;
    for(u level=0;level<4&&g.mass;level++){
        time=Clock::now();
        Lift l(g,p);
        for(auto&q:h.pin)l.locate(g,q);
        Positions many(h.pin);Plan plan(l.h,l.pin,&many);
        build+=age(time);++used;
        Link route(l.h);
        V<u> now;now.reserve(plan.h.mass);
        for(u j=0;j<g.mass;j++){
            u id=route.slots[j].label;
            if(plan.def[l.h.a[id].from]!=id)now.push_back(rows[j]);
        }
        assert(now.size()==plan.h.mass);
        bool same=g.mass==now.size();
        rows=move(now);g=move(plan.h);p=plan.pin;
        validate(rows,h,g,t);
        if(same)break;
    }
    time=Clock::now();Link route(g);Prev r(g,route);
    V<Hit> hits;
    for(auto q:h.pin)hits.push_back(r.advance(q,4));
    auto tail=age(time);
    u crossed=0,touched=0;
    V<bool> distinct(g.mass),at(b.n);
    V<u> position(b.n,none);
    if(block){
        u y=primary;
        for(u j=0;j<b.n;j++){
            assert(position[y]==none&&t.F[y]==truth[j]);position[y]=j;y=t.P[y];
        }
        assert(y==primary);
    }
    for(u i=0;i<h.pin.size();i++){
        ++advanced;
        auto [j,delta]=hits[i];u x=h.row[i];
        for(u d=0;d<4;d++)x=t.P[x];
        u y=rows[route.slots[j].next];
        for(u d=0;d<delta;d++)y=t.P[y];
        assert(x==y);
        if(r.advance(h.pin[i],0).from!=j)++crossed;
        if(!distinct[j]){distinct[j]=true;++touched;}
        if(block){assert(!at[position[x]]);at[position[x]]=true;}
    }
    for(auto x:h.frozen){
        for(u d=0;d<4;d++)x=t.P[x];
        if(block){assert(!at[position[x]]);at[position[x]]=true;}
    }
    if(!block)return;
    u counts=0,all=0;u longest=0;
    for(u i=0;i<b.n;i++){
        u len=0;while(len<4&&truth[(i+len)%b.n]==truth[i])++len;
        if(len==4){++all;assert(at[(i+4)%b.n]);}
    }
    for(u i=0;i<b.n;){
        u end=i+1;
        while(end<b.n&&end<i+4&&truth[end]==truth[i])end++;
        if(end==i+4){assert(end<b.n&&at[end]);++counts;++end;}
        i=end;
    }
    u root=none,first=none;
    if(g.mass){
        root=g.v[p.at].base+p.pos;
        first=r.incoming[root].label;
        assert(p.shift<g.a[first].len);
        for(auto&e:g.a)longest=max(longest,e.len);
    }
    probed+=counts;
    cout<<block<<'\t'<<b.n<<'\t'<<b.k<<'\t'<<used<<'\t'<<g.mass<<'\t'<<g.a.size()<<'\t'<<ticks.size()<<'\t'<<h.pin.size()<<'\t'<<h.frozen.size()<<'\t'<<touched<<'\t'<<crossed<<'\t'<<all<<'\t'<<counts<<'\t'<<longest<<'\t'<<(first==none?0:g.a[first].len)<<'\t'<<p.shift<<'\t'<<clock<<'\t'<<initial<<'\t'<<build<<'\t'<<tail<<'\n';
}
void tiny(){
    for(u n=1;n<=10;n++)for(u code=0;code<(1u<<n);code++){
        V<u>a,r;
        for(u i=0;i<n;i++){
            byte_t x=(code>>i)&1;
            if(a.size()&&byte_t(a.back())==x)a.back()+=256;else a.push_back(256+x);
            r.push_back(i);
        }
        Builder b(a);Truth t(a,false);
        for(u k:{0,1,4,8}){
            while(b.k<k)b.advance();
            audit(0,b,t,r,0,{},0);
        }
    }
}
int main(int argc,char**argv){
    tiny();cerr<<"tiny active "<<checked<<" projections, frozen "<<frozen<<" and active advances "<<advanced<<'\n';
    if(argc==1)return 0;
    assert(argc==3||argc==4);
    ifstream in(argv[1],ios::binary),raw(argv[2],ios::binary);assert(in&&raw);
    u block=0;checked=frozen=advanced=0;
    cout<<"block\tn\tk\tsteps\tm\tpackets\tsites\tactive\tfrozen\ttouched\tcrossed\tequal\ttrue\tlongest\tfirst\tshift\tq_ns\tinitial_ns\tproject_ns\tlast_ns\n";
    while(in.peek()!=EOF){
        ++block;u r=read32(in);V<u>a(r);
        in.read((char*)a.data(),4*r);assert(in);
        Builder b(a);u mark=read32(raw);
        Bytes ref(b.n);raw.read((char*)ref.data(),b.n);assert(raw);
        Truth t(a,false);
        auto time=Clock::now();
        auto ticks=TripleCover(b.l).starts(b.l);auto ns=age(time);
        for(u k:{0,8}){
            while(b.k<k)b.advance();
            audit(block,b,t,ticks,mark,ref,ns);
        }
        if(argc==4&&block==u(atoi(argv[3])))break;
    }
    if(argc==3)assert(block==431&&raw.peek()==EOF&&probed==2*12029);
    cerr<<block<<" blocks, active "<<checked<<" projections, "<<frozen<<" frozen and "<<advanced<<" active advances, "<<probed<<" counts\n";
}
