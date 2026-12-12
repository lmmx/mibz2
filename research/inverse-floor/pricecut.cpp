#include "sandwich.hpp"
using namespace sandwich;
using cost=std::int64_t;
struct Point {
    cost moved=0,cuts=0;
    bool operator==(Point q)const{return moved==q.moved&&cuts==q.cuts;}
    Point&operator+=(Point q){moved+=q.moved;cuts+=q.cuts;return *this;}
};
struct Price{
    cost p=0,q=0;
    cost operator()(Point x)const{return q*x.moved+p*x.cuts;}
};
struct Network {
    struct Edge{u y,back;cost cap,old;};
    V<V<Edge>> g;
    V<u> depth,cursor,line;
    u s,t;
    static constexpr cost inf=cost(1)<<55;
    void start(u n){
        s=n;t=n+1;
        g.resize(n+2);for(auto&z:g)z.clear();
    }
    void add(u x,u y,cost p,cost q=0){
        assert(x!=y&&p>=0&&q>=0);
        g[x].push_back({y,u(g[y].size()),p,p});g[y].push_back({x,u(g[x].size()-1),q,q});
    }
    void search(u root,bool reverse){
        line.clear();depth.assign(g.size(),0);
        line.push_back(root);depth[root]=1;
        for(u j=0;j<line.size();j++){
            u x=line[j];
            for(auto e:g[x])if(!depth[e.y]&&(reverse?g[e.y][e.back].cap:e.cap)){
                depth[e.y]=depth[x]+1;line.push_back(e.y);
            }
        }
    }
    cost push(u x,cost amount){
        if(x==t)return amount;
        cost used=0;
        for(auto&j=cursor[x];j<g[x].size();j++){
            auto&e=g[x][j];
            if(!e.cap||depth[e.y]!=depth[x]+1)continue;
            auto h=push(e.y,std::min(amount-used,e.cap));
            e.cap-=h;g[e.y][e.back].cap+=h;used+=h;
            if(used==amount)return used;
        }
        return used;
    }
    cost solve(){
        cost ans=0;
        for(;;){
            search(s,false);
            if(!depth[t])return ans;
            cursor.assign(g.size(),0);
            auto d=push(s,inf);
            assert(d>0);ans+=d;
        }
    }
    void certify(cost v)const{
        for(u x=0;x<g.size();x++){
            cost net=0;
            for(auto e:g[x]){
                auto rev=g[e.y][e.back];
                assert(e.cap>=0&&rev.y==x&&e.old-e.cap==rev.cap-rev.old);
                net+=e.old-e.cap;
            }
            assert(net==(x==s?v:x==t?-v:0));
        }
    }
};
struct Curve{
    V<Bracket> cases;
    Network g;
    V<Point> lo,hi; V<Bytes> minmark,maxmark;
    Point lhs,rhs;
    Point place(const Bracket&b,bool reverse)const{
        auto mark=[&](u x){return bool(g.depth[x])!=reverse;};
        Point z{b.f.lo,b.f.fine};
        for(u x=0;x<b.terms.size();x++){
            auto e=b.terms[x];
            if(mark(x)){
                z.moved++;z.cuts+=e.bias;
                if(e.child)assert(mark(e.child-1));
            }
            if(e.right)z.cuts+=mark(x)!=mark(e.right-1);
        }
        assert(z.cuts>=0);return z;
    }
    void run(Price r){
        lhs={};rhs={};lo.clear();hi.clear();minmark.clear();maxmark.clear();
        for(auto&b:cases){
            g.start(b.terms.size());
            cost base=r({b.f.lo,b.f.fine});
            for(u x=0;x<b.terms.size();x++){
                auto e=b.terms[x];
                auto unary=r.q+r.p*e.bias;
                if(unary<0){base+=unary;g.add(g.s,x,-unary);}
                else if(unary>0)g.add(x,g.t,unary);
                if(e.right)g.add(x,e.right-1,r.p,r.p);
                if(e.child)g.add(x,e.child-1,Network::inf);
            }
            auto dual=g.solve();
            g.certify(dual);
            auto l=place(b,false);minmark.emplace_back();
            for(u x=0;x<b.f.m;x++)minmark.back().push_back(bool(g.depth[x]));
            g.search(g.t,true);
            auto h=place(b,true);maxmark.emplace_back();
            for(u x=0;x<b.f.m;x++)maxmark.back().push_back(!g.depth[x]);
            assert(l.moved<=h.moved&&r(l)==r(h)&&r(l)==base+dual);
            lo.push_back(l);hi.push_back(h);
            lhs+=l;rhs+=h;
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);
    std::ifstream f(argv[1],std::ios::binary);
    Curve c;c.cases.resize(431);
    Point left,right;
    for(auto&b:c.cases){
        b.read(f);left+={b.f.lo,b.f.fine};right+={b.f.hi,b.f.coarse};
    }
    assert(f.peek()==EOF&&left.moved==1704159&&right.moved==2036522);
    constexpr cost want=1840650;
    std::cout<<"p\tq\tlow\thigh\tcuts\tfew\tbound\n";
    for(u trial=0;;trial++){
        assert(trial<32&&left.moved<want&&right.moved>want&&left.cuts>right.cuts);
        auto rise=right.moved-left.moved,fall=left.cuts-right.cuts,a=std::gcd(rise,fall);
        Price p{rise/a,fall/a};
        c.run(p);auto x=c.lhs,y=c.rhs;
        cost lower=(p(x)-p.q*want+p.p-1)/p.p;
        std::cout<<p.p<<'\t'<<p.q<<'\t'<<x.moved<<'\t'<<y.moved<<'\t'<<x.cuts<<'\t'<<y.cuts<<'\t'<<lower<<'\n';
        if(y.moved<want){assert(y.moved>left.moved);left=y;continue;}
        if(x.moved>want){assert(x.moved<right.moved);right=x;continue;}
        // bisection among whole-block maximizers suffices if the
        // reachable split improvement includes the ceiling bound.
        auto take=x.cuts-lower;
        V<int> back(take+1,-1);back[0]=431;
        for(u i=0;i<c.lo.size();i++){
            auto delta=c.lo[i].cuts-c.hi[i].cuts;
            if(!delta)continue;
            for(cost j=take;j>=delta;j--)if(back[j]<0&&back[j-delta]>=0)back[j]=i;
        }
        V<b> use(431);
        auto j=take;
        while(back[j]<0)--j;
        while(j>0){
            u i=back[j];assert(!use[i]);use[i]=1;
            j-=c.lo[i].cuts-c.hi[i].cuts;
        }
        std::ofstream out(argv[2],std::ios::binary);
        Point actual;
        for(u i=0;i<431;i++){
            actual+=use[i]?c.hi[i]:c.lo[i];std::cerr<<u(use[i]);
            auto&v=use[i]?c.maxmark[i]:c.minmark[i];
            out.write((const char*)v.data(),v.size());assert(out);
        }
        std::cerr<<"\npaid "<<actual.moved<<" splits "<<actual.cuts<<" lower "<<lower<<" slack "<<want-actual.moved<<'\n';
        assert(actual.moved<=want&&actual.cuts>=lower);
        break;
    }
}
