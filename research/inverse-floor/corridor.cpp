#include "together.hpp"
#include <queue>
#include <sstream>
#include <cassert>
#include <omp.h>
using namespace residence;
// Discard any assumption about how the chain was filtered. Work only
// on its remaining line numbers. Price cold edges separately. Retain
// the largest-cardinality subset of internal intervals.
u independent(const V<u>&address,u lines,u cap){
    u n=address.size(),distinct=0;
    V<u> next(n),seen(lines,n);
    for(u i=n;i--;){
        auto x=address[i];next[i]=seen[x];distinct+=(seen[x]==n);seen[x]=i;
    }
    std::priority_queue<u> busy;
    Bytes ok(n);u live=0,miss=distinct-std::min(distinct,cap);
    for(u i=0;i<n;i++){
        live-=ok[i];
        if(next[i]!=n){
            ok[next[i]]=1;
            busy.push(next[i]);live++;
            if(live>cap){
                auto j=busy.top();busy.pop();
                assert(ok[j]&&j>i);ok[j]=0;live--;miss++;
            }
        }
    }
    assert(!live);return miss;
}
// Work with full cost per line, no normalization by the optimum
// so far. Suppression keeps the held state as an explicit option.
i64 independent(const Chain&c,const V<Coupled::Price>&at,u penalty){
    struct Record{i64 a=0,b=0,d=0,base=0,slow=0;};
    V<Record> by(c.lines);i64 x=0,y=0;
    for(u i=0;i<c.n;i++){
        if(i%256==0){x+=at[i/256].x;y+=at[i/256].y;}
        auto&r=by[c.rows[i]];
        auto inner=r.d+(x-r.base)+(y-r.slow),outer=r.b+(y-r.slow);
        i64 demand=std::min({inner+4096,outer+12288,r.a+36864});
        r.a=std::min(demand,r.a+penalty);
        r.b=std::min(demand,outer+penalty);
        r.d=std::min(demand,inner+penalty);
        r.base=x;r.slow=y;
    }
    i64 answer=-x*512-y*4096;
    for(auto&r:by)answer+=r.a;
    return answer;
}
struct Audit{
    u cut=0,pieces=0,edge=0,m1=0,m2=0,cost=0,peak=0,front=0,back=0;
    std::array<u,9> bins{};
    wide hash=0;
    void observe(const Chain&c,const V<b>&choice){
        V<u> kept;
        u gap=0;
        auto finish=[&](){
            if(!gap)return;
            pieces++;peak=std::max(peak,gap);edge+=gap-1;cut+=gap;
            bins[std::min(u(std::bit_width(gap))-1,8u)]++;
            if(kept.empty())front=gap;
            gap=0;
        };
        for(u i=1;i<=c.n;i++){
            if(!choice.empty()&&choice[i]>=4){gap++;continue;}
            finish();kept.push_back(c.line(i));hash=hash*509+i;
        }
        back=gap;finish();assert(edge==cut-pieces);
        m1=independent(kept,c.lines,512);m2=independent(kept,c.lines,4096);
        cost=u(kept.size())*4+8*m1+24*m2;
    }
};
int main(int argc,char**argv){
    assert(argc==4);
    std::ifstream input(argv[1],std::ios::binary),plan(argv[2]);assert(input&&plan);
    std::array<std::array<u,431>,4> labels{};
    std::string s;std::getline(plan,s);u seen=0;
    while(std::getline(plan,s)){
        std::replace(s.begin(),s.end(),',',' ');std::istringstream f(s);
        u k,t,q;f>>k>>t>>q;if(k!=10||t!=838800)continue;
        assert(q==seen++);
        for(auto&x:labels[q]){f>>x;assert(f&&x<=20);}
    }
    assert(seen==4);
    u workers=std::stoul(argv[3]);assert(workers&&workers<=3);
    std::cout<<"i\tq\tn\tlambda\tdual\tcut\tpieces\tedge\tpeak\tfront\tback\tm1\tm2\twork\tkept_hash";
    for(u i=0;i<=8;i++)std::cout<<"\tb"<<i;
    std::cout<<'\n';
    for(u start=0;start<431;start+=15){
        u m=std::min(431-start,15u);
        V<Chain> group(m);
        for(auto&c:group){
            u n;input.read((char*)&n,4);assert(input);
            c.alloc(n*4);c.rows.resize(n);c.n=n;
            input.read((char*)c.rows.data(),n*4);assert(input);
        }
        V<std::string> lines(m);
        #pragma omp parallel for schedule(dynamic,1) num_threads(workers)
        for(u j=0;j<m;j++){
            u i=j+start;
            Coupled t;std::ostringstream o;
            auto&c=group[j];Intervals h;h.build(c);
            auto p=t.search(c,h,16*1024,18);
            i64 v=independent(c,p.at,16*1024);
            assert(v==p.certificate);
            std::array<Audit,21> trials{};
            std::array<bool,21> done{};
            for(u q=0;q<4;q++){
                u d=labels[q][i];auto&a=trials[d];
                if(!done[d]){
                    if(!d)a.observe(c,{});
                    else if(d==16)a.observe(c,p.witness);
                    else a.observe(c,t.search(c,h,d*1024,18).witness);
                    done[d]=true;
                }
                o<<i<<'\t'<<q<<'\t'<<c.n<<'\t'<<d<<'\t'<<v;
                for(auto val:{a.cut,a.pieces,a.edge,a.peak,a.front,a.back,a.m1,a.m2,a.cost})o<<'\t'<<val;
                o<<'\t'<<a.hash;
                for(u z:a.bins)o<<'\t'<<z;
                o<<'\n';
            }
            lines[j]=o.str();
        }
        for(auto&s:lines)std::cout<<s;
        std::cout.flush();std::cerr<<"through "<<start+m-1<<"\n";
    }
    assert(input.peek()==EOF);
}
