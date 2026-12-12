#include "geometry.hpp"
using namespace coarse;
struct Prices{
    L m=0,all=0,u=0,tiles=0,choice=0,inc=0,rules=0,cohort=0,atom=0,lit=0,real=0,extra=0,stable=0,lines=0,buckets=0,next=0,dual=0,aff=0,deep[5]{},over[5]{};
    void show(int i,int f,int cap){
        std::cout<<i<<','<<f<<','<<cap;
        for(auto v:{m,all,u,tiles,choice,inc,rules,cohort,atom,lit,real,extra,stable,lines,buckets,next,dual,aff})std::cout<<','<<v;
        for(int j=1;j<5;j++)std::cout<<','<<deep[j]<<','<<over[j];
        std::cout<<'\n';
    }
};
// Recheck every band / label by stepping the actual dense LF of a
// changed column. No promise that this column has a single marked orbit.
void check(const Column&c,const Data&d,const Model&q,const Bytes&alpha,bool gold,const Bytes&decoded,U crc0){
    V rank(c.n,-1),lf(c.n);
    Bytes a(c.n);
    int id=0;
    for(auto r:c.runs)for(int i=r.source;i<r.source+r.len;++i){
        if(r.len<=16||i==c.primary){
            a[i]=alpha[id];rank[i]=id++;
        }else a[i]=r.symbol;
    }
    assert(id==d.m&&rank[c.primary]==d.mark);
    std::array<int,256> h{};for(auto z:a)h[z]++;
    std::exclusive_scan(h.begin(),h.end(),h.begin(),0);
    for(int j=0;j<c.n;j++)lf[j]=h[a[j]]++;
    auto order=q.actual(alpha);
    int budget=c.n;
    for(int i=0;i<c.n;i++)if(rank[i]>=0){
        int t=order[rank[i]],x=i;auto&w=d.dict[q.word[t]];
        int k=w.size();
        do{
            assert(k>0&&w[k-1]==a[x]);--k;--budget;x=lf[x];
        }while(rank[x]<0);
        assert(!k&&rank[x]==q.dest[t]);
    }
    assert(!budget);
    if(!gold)return;
    Bytes pre;
    int s=d.mark;
    for(int k=0;k<d.m;k++){
        int t=order[s];auto&w=d.dict[q.word[t]];
        pre.insert(pre.end(),w.rbegin(),w.rend());s=q.dest[t];
    }
    assert(s==d.mark&&int(pre.size())==c.n);
    Bytes out;int last=-1,n=0;
    for(auto it=pre.rbegin();it!=pre.rend();++it){
        int x=*it;
        if(n==4){out.insert(out.end(),x,last);n=0;last=-1;}
        else{out.push_back(x);n=last==x?n+1:1;last=x;}
    }
    assert(n!=4&&out.size()+4==decoded.size()&&std::equal(out.begin(),out.end(),decoded.begin()+4)&&crc(out)==crc0);
}
void trial(int i,const Column&c,const Data&d,Split f,int cap,const Bytes&gold,U crc0,std::mt19937&gen){
    Model q(c,d,f,cap?cap:c.n);
    if(!cap){
        if(f.kind==0)check(c,d,q,d.letters,true,gold,crc0);
        check(c,d,q,q.rearrange(gen),false,gold,crc0);
    }
    auto adj=q.actual(d.letters);
    Prices a{};a.m=q.m;
    V unknown(q.m);vector<W> v,z;
    for(auto u:q.cells){
        if(!f.test(u.group))continue;
        a.all+=u.n;++a.tiles;
        if(u.last-u.first==1)continue;
        a.u+=u.n;a.choice++;a.inc+=u.last-u.first;
        bool cohort=true;
        for(int j=0;j<u.n;++j)unknown[q.x[u.pos+j]]=1;
        for(int l=u.first;l<u.last;++l){
            auto p=q.parts[l];int j=0;
            for(;j<p.n;){
                ++a.rules;j=q.run[p.t+j]-p.t;
            }
            if(q.run[p.t]<p.t+p.n)cohort=false;
            else a.aff+=p.n;
        }
        if(cohort)a.cohort+=u.n;
    }
    auto step=[&](int t){return q.run[t]-t;};
    sweep(q,[&](int t){return std::pair{W(d.dict[q.word[t]].size()),step(t)};},v);
    for(int s=0;s<q.m;++s)if(unknown[s]){
        a.stable+=v[s]!=0;a.lit+=v[s]==1;a.real+=d.dict[q.word[adj[s]]].size()==1;
        assert(!v[s]||v[s]==d.dict[q.word[adj[s]]].size());
    }
    sweep(q,[&](int t){return std::pair{W(1+q.dest[t]/16),std::min(step(t),16-q.dest[t]%16)};},v);
    for(int s=0;s<q.m;++s)if(unknown[s])a.lines+=v[s]!=0;
    sweep(q,[&](int t){int y=q.dest[t];return std::pair{W(1+q.cell[y]),1};},v);
    for(int s=0;s<q.m;++s)if(unknown[s])a.buckets+=v[s]!=0;
    sweep(q,[&](int t){int y=q.dest[t];return std::pair{W(1+q.cells[q.cell[y]].group),1};},v);
    for(int s=0;s<q.m;++s)if(unknown[s])a.next+=v[s]!=0;
    z.assign(q.m,1);vector<W> actual(q.m),old;
    for(int j=1;j<=4;++j){
        a.over[j]=sweep(q,[&](int t){
            if(j==1)return std::pair{W(q.atom[t]),step(t)};
            auto suffix=z[q.dest[t]];
            return std::pair{suffix?(suffix<<16)|W(q.atom[t]):W(0),1};
        },v);
        old=actual;
        for(int s=0;s<q.m;++s){
            int t=adj[s];actual[s]=W(q.atom[t])|(old[q.dest[t]]<<16);
            assert(v[s]==0||v[s]==actual[s]);
            if(!unknown[s]||!v[s])continue;
            ++a.deep[j];
            if(j==1){++a.atom;a.extra+=d.dict[q.word[t]].size()-1;}
            if(j==2)a.dual++;
        }
        z.swap(v);
    }
    a.show(i,f.kind,cap);
}
// Small cases. Enumerate all static arrangements of a single tile
// and compare every returned consensus value, including unknowns.
[[gnu::noinline]] bool again(Bytes&x){return std::next_permutation(x.begin(),x.end());}
[[gnu::noinline]] void sorted(Bytes&x){std::sort(x.begin(),x.end());}
void tiny(std::mt19937&g){
    L trials=0,count=0;
    for(int n=1;n<=9;n++)for(int b=0;b<180;++b){
        Bytes raw(n);for(auto&x:raw)x=g()%4;
        Data d{};d.m=d.n=n;d.p=g()%n;d.letters=raw;
        auto c=from(raw,d.p);
        sorted(raw);
        V value;
        int j=0;
        for(auto a:raw){
            d.dict.push_back(Bytes{a});d.bands.push_back({j+1,j,j});
            ++j;value.push_back(g()%3+1);
        }
        Model q(c,d,Split{0},n);
        vector<W> got;
        sweep(q,[&](int t){return std::pair{W(value[t]),1};},got);
        V ref(n,-1);
        do{
            auto map=q.actual(raw);
            for(int i=0;i<n;++i){
                if(ref[i]<0)ref[i]=value[map[i]];
                else if(ref[i]!=value[map[i]])ref[i]=0;
            }
            ++count;
        }while(again(raw));
        for(j=0;j<n;++j)assert(int(got[j])==ref[j]);
        trials++;
    }
    std::cout<<"tiles "<<trials<<" layouts "<<count<<" all first answers exact\n";
}
int main(int argc,char**argv){
    std::mt19937 rng(1412);
    if(argc==1){tiny(rng);return 0;}assert(argc>=3);
    std::cout<<"block,kind,cap,m,all,unknown,tiles,mixed,inc,rules,cohort,atom,lit,real,extra,stable,lines,buckets,next,dual,aff,d1,r1,d2,r2,d3,r3,d4,r4\n";
    for(int i=0;i<(argc>=4?atoi(argv[3]):431);i++){
        auto crc=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(crc)+".bands"))continue;
        auto d=Data::load(argv[2],crc);auto c=read(stem(argv[1],i));
        auto gold=file(stem(argv[1],i)+".block");
        for(int j=0;j<4;++j)for(int cap:{0,16,64})trial(i,c,d,Split{j},cap,gold,crc,rng);
    }
}
