#define REPAIR_LIBRARY
#include "repairs.cpp"
struct Span{
    u lo,hi,place;
    u at(u x)const{assert(lo<=x&&x<hi);return place+x-lo;}
};
struct Arc{u from,to,begin,length,tag;};
struct Layout{
    V<Span> direct,chain;
    V<B> strip;
    u vertices=0,arcs=0,trails=0,adjacent=0,work=0,n=0;
    static void collapse(V<Span>&s){
        u at=0;
        for(auto r:s){
            if(at>0&&s[at-1].hi==r.lo&&s[at-1].at(r.lo-1)+1==r.place)s[at-1].hi=r.hi;
            else s[at++]=r;
        }
        s.resize(at);
    }
    static const Span* lookup(const V<Span>&m,u x){
        auto it=upper_bound(m.begin(),m.end(),x,[](u x,Span b){return x<b.lo;});
        if(it==m.begin()||x>=(it-1)->hi)return nullptr;
        return &*(it-1);
    }
    u resolve(const Strip&old,u x)const{
        auto extra=lookup(direct,x);
        if(extra)return extra->place;
        auto v=upper_bound(old.lo.begin(),old.lo.end(),x)-old.lo.begin()-1;
        u pos=old.origin[v];
        auto s=lookup(chain,pos);
        assert(s);
        return s->at(pos);
    }
    Layout(const Strip&t,const Extension&e){
        u k=t.k;
        V<u> key,heads;
        u p=0;
        for(u end:t.ends){
            heads.push_back(p);key.push_back(p);key.push_back(end-k);
            p=end;
        }
        for(u i:e.fiction){key.push_back(i-1);key.push_back(i);heads.push_back(i);}
        V<Arc> edges;
        u owner=0;
        for(auto c:e.uncovered){
            while(c.lo>=t.lo[owner+1])++owner;
            assert(c.hi<=t.lo[owner+1]);
            u x=t.origin[owner],y=t.origin[c.edge];
            key.push_back(x);key.push_back(y);
            edges.push_back({x,y,x,1,u(direct.size())});
            direct.push_back({c.lo,c.hi,NONE});
        }
        sort(key.begin(),key.end());
        key.resize(unique(key.begin(),key.end())-key.begin());
        sort(heads.begin(),heads.end());
        u h=0;
        for(u i=1;i<key.size();i++){
            u a=key[i-1],b=key[i];
            while(h<heads.size()&&heads[h]<b)++h;
            if(h==heads.size()||heads[h]>b)edges.push_back({a,b,a,b-a,NONE});
        }
        vertices=key.size();arcs=edges.size();
        V<u> base(vertices+1),incoming(vertices),take,seq(arcs),jump,stack,route;
        for(auto&v:edges){
            v.from=lower_bound(key.begin(),key.end(),v.from)-key.begin();
            v.to=lower_bound(key.begin(),key.end(),v.to)-key.begin();
            ++base[v.from+1];++incoming[v.to];
            n+=v.length;
        }
        partial_sum(base.begin(),base.end(),base.begin());
        take=base;
        for(u i=0;i<arcs;i++)seq[take[edges[i].from]++]=i;
        take=base;
        for(u i=0;i<vertices;i++){
            u out=base[i+1]-base[i],in=incoming[i];
            assert(out&&in);
            incoming[i]=in>out?in-out:0;
            if(out>in)jump.insert(jump.end(),out-in,i);
        }
        V<pair<u,u>> dfs;
        auto tour=[&](u start){
            dfs.emplace_back(start,NONE);
            route.clear();
            while(!dfs.empty()){
                auto [i,a]=dfs.back();
                if(i==vertices&&!jump.empty()){
                    dfs.emplace_back(jump.back(),NONE);jump.pop_back();
                }else if(i<vertices&&take[i]<base[i+1]){
                    u j=seq[take[i]++];dfs.emplace_back(edges[j].to,j);
                }else if(i<vertices&&incoming[i]){
                    --incoming[i];dfs.emplace_back(vertices,NONE);
                }else{
                    dfs.pop_back();route.push_back(a);
                }
            }
            u last=NONE;
            auto close=[&](){
                if(last!=NONE){
                    ++trails;
                    auto x=t.data.begin()+key[last];
                    strip.insert(strip.end(),x,x+k);
                    last=NONE;
                }
            };
            for(auto it=route.rbegin();it!=route.rend();it++){
                if(*it==NONE){close();continue;}
                auto a=edges[*it];
                assert(last==NONE||a.from==last);
                last=a.to;
                if(a.tag==NONE)chain.push_back({a.begin,a.begin+a.length,u(strip.size())});
                else direct[a.tag].place=strip.size();
                strip.insert(strip.end(),t.data.begin()+a.begin,t.data.begin()+a.begin+a.length);
                work++;
            }
            close();
        };
        if(jump.size())tour(vertices);
        for(u j=0;j<vertices;j++)if(take[j]<base[j+1])tour(j);
        assert(arcs==work&&strip.size()==n+trails*k);
        sort(chain.begin(),chain.end(),[](Span a,Span b){return a.lo<b.lo;});
        collapse(chain);
        // Equalities inside a direct interval are constant, not translations.
        // Only consecutive singletons could be merged by changing its type.
        adjacent=chain.size()+direct.size();
    }
};
void inspect(const V<u>&input,u block){
    Ranks r(input);Level a,b;
    a.lo={0,r.n};
    array<V<Edge>,256>piles;
    u limit=block?31:9;
    for(u k=1;k<=limit;k++){
        b.refine(r,a,piles);
        if(!block||k==limit){
            Strip t;t.construct(b,a,k);
            Extension ext;
            auto z=trial(r,b,a,t,k+1,&ext);
            Layout p(t,ext);
            // Only the verifier now uses W classes, or walks even a single rank.
            Level w;w.refine(r,b,piles);
            Strip control;control.construct(w,b,k+1);
            assert(control.size()==p.n&&control.b==p.trails&&control.data.size()==p.strip.size());
            V<bool> read(p.strip.size());
            for(u i=0;i<control.size();++i){
                auto at=p.resolve(t,control.lo[i]);
                assert(!read[at]);read[at]=true;
                assert(at+k+1<=p.strip.size());
                assert(!memcmp(p.strip.data()+at,control.data.data()+control.origin[i],k+1));
                for(u q=control.lo[i]+1;q<control.lo[i+1];q++)assert(at==p.resolve(t,q));
            }
            if(block)cout<<block<<'\t'<<r.n<<'\t'<<p.n<<'\t'<<p.trails<<'\t'<<p.strip.size()<<'\t'<<p.vertices<<'\t'<<p.arcs<<'\t'<<p.direct.size()<<'\t'<<p.chain.size()<<'\t'<<p.adjacent<<'\t'<<t.size()<<'\t'<<z.suspect<<'\t'<<z.dead<<'\n';
        }
        swap(a,b);
    }
}
int main(int argc,char**argv){
    for(u n=1;n<=10;n++)for(u i=0;i<(1u<<n);i++){
        V<u> input;
        for(u j=0;j<n;j++){
            B b=(i>>j)&1;
            if(input.size()&&B(input.back())==b)input.back()+=256;
            else input.push_back(256+b);
        }
        inspect(input,0);
    }
    cerr<<"binary L through 10, k=1..9, all ranks passed\n";
    if(argc==1)return 0;
    ifstream in(argv[1],ios::binary);assert(in);
    u block=0;
    cout<<"block\tn\tdW\ttrails\tstore\tvertices\tarcs\tnew\tchains\tpiecewise\told\tseeds\tfake\n";
    while(in.peek()!=EOF){
        u r=read32(in);
        V<u> input(r);
        in.read((char*)input.data(),4*r);assert(in.good());
        inspect(input,++block);
    }
    assert(block==431);
    cerr<<block<<" corpus blocks all ranks\n";
}
