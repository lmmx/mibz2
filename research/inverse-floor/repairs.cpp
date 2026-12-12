#define main spectrum_initial_test
#include "spectrum.cpp"
#undef main
struct Interval{u lo,hi,edge;bool follows;};
struct Extension{V<Interval> uncovered;V<u> fiction;};
struct Measure{
    u suspect=0,enters=0,spans=0,forks=0,extra=0,dead=0,missing=0,examined=0;
    uint64_t work=0;
};
Measure trial(const Ranks&r,const Level&v,const Level&prev,const Strip&t,u W,Extension* emit=nullptr){
    const u s=W-t.k,m=v.size();
    assert(s>0);
    V<u> deg(prev.size()),out(prev.size()),source(m),ordered(m);
    u a=0;
    for(u e=0;e<m;++e){
        ++deg[v.suffix[e]];
        if(v.lo[e]==prev.lo[a+1])++a;
        ++out[a];source[e]=a;
    }
    for(u e=0;e<m;++e){
        auto i=upper_bound(t.ends.begin(),t.ends.end(),t.origin[e])-t.ends.begin();
        ordered[t.origin[e]-(t.k-1)*i]=e;
    }
    Measure z;
    u start=0;
    V<bool> bad(m),full(m),risk(m),found(m);
    for(u i=0;i<t.b;++i){
        u stop=t.ends[i]-(t.k-1)*(i+1);
        u last=start,pair=start;
        z.extra+=min(s,stop-start);
        for(u j=start;j<stop;j++){
            u e=ordered[j],x=source[e];
            if(deg[x]>1)last=j;
            if(out[x]>1)pair=last;
            bad[e]=j-last<s;
            full[e]=j-start>=s;
            risk[e]=full[e]&&j-pair<s;
            z.suspect+=bad[e];
            z.forks+=risk[e];
        }
        start=stop;
    }
    assert(start==m&&z.suspect<=s*(t.b+2*(m-prev.size())));
    V<Interval> list;
    for(u e=0;e<m;e++)if(bad[e]){
        list.push_back({v.lo[e],v.lo[e+1],e,full[e]});
        z.spans+=v.lo[e+1]-v.lo[e];
    }
    // The only extensions actually enumerated are in the suspect family.
    array<V<Interval>,256> piles;
    for(u d=1;d<=s;d++){
        z.work+=list.size();
        u i=0,stamp=0;array<u,256> seen{};
        for(auto&q:list){
            ++stamp;
            for(u x=q.lo;x<q.hi;){
                while(x>=r.l[i].x+r.l[i].w)++i;
                auto [lo,y,len,c]=r.l[i];
                u end=min(lo+len,q.hi);
                auto&queue=piles[c];
                if(seen[c]!=stamp){
                    bool ok=q.follows&&c==t.data[t.origin[q.edge]-d];
                    queue.push_back({y+(x-lo),y+(end-lo),q.edge,ok});
                    seen[c]=stamp;
                }else{
                    assert(queue.back().hi==y+(x-lo));
                    queue.back().hi=y+(end-lo);
                }
                x=end;
            }
        }
        list.clear();
        for(auto&pile:piles){
            list.insert(list.end(),pile.begin(),pile.end());
            pile.clear();
        }
    }
    z.examined=list.size();
    for(auto&e:list){
        if(!e.follows){++z.missing;if(emit)emit->uncovered.push_back(e);}
        else{assert(!found[e.edge]);found[e.edge]=true;}
        z.enters+=e.hi-e.lo;
    }
    assert(z.enters==z.spans);
    for(u e=0;e<m;e++)if(bad[e]&&full[e]&&!found[e]){
        assert(risk[e]);z.dead++;if(emit)emit->fiction.push_back(t.origin[e]);
    }
    return z;
}
void run_trial(const V<u>&input,u block){
    Ranks r(input);
    Level a,b;a.lo={0,r.n};
    array<V<Edge>,256> pile;
    V<Measure> score;
    V<u> counts{1},flat{0},trails{0};
    u limit=block?32:10;
    for(u k=1;k<=limit;k++){
        b.refine(r,a,pile);
        counts.push_back(b.size());
        bool pick=!block||k==16||k==24||k==28||k==30||k==31;
        if(pick&&k<limit){
            Strip t;t.construct(b,a,k);
            if(block)score.push_back(trial(r,b,a,t,limit));
            else for(u W=k+1;W<=limit;W++)score.push_back(trial(r,b,a,t,W));
            flat.push_back(t.data.size());trails.push_back(t.b);
        }else{flat.push_back(0);trails.push_back(0);}
        swap(a,b);
    }
    u idx=0;
    for(u k=1;k<limit;k++)if(flat[k]){
        for(u W=block?limit:k+1;W<=limit;W++){
            const auto&z=score[idx++];
            assert(z.examined==z.suspect+counts[W]-counts[k]);
            assert(z.missing==counts[W]-counts[k]+z.extra+z.dead);
            assert(z.dead<=z.forks);
            if(block)cout<<block<<'\t'<<r.n<<'\t'<<k<<'\t'<<counts[k]<<'\t'<<counts[W]<<'\t'<<trails[k]<<'\t'<<flat[k]<<'\t'<<z.suspect<<'\t'<<z.spans<<'\t'<<z.examined<<'\t'<<z.extra<<'\t'<<z.forks<<'\t'<<z.dead<<'\t'<<z.missing<<'\t'<<z.work<<'\n';
        }
    }
    assert(idx==score.size());
}
#ifndef REPAIR_LIBRARY
int main(int argc,char**argv){
    for(u n=1;n<=10;n++) for(u i=0;i<(1u<<n);i++){
        V<u> input;
        for(u k=0;k<n;k++){
            B b=(i>>k)&1;
            if(!input.empty()&&B(input.back())==b)input.back()+=256;
            else input.push_back(256+b);
        }
        run_trial(input,0);
    }
    cerr<<"binary through 10, W=2..10, k=1..W-1 passed\n";
    if(argc==1)return 0;
    ifstream in(argv[1],ios::binary);
    assert(in);
    u block=0;
    cout<<"block\tn\tk\td\tdW\ttrails\tflat\troots\tmass\texamined\tstarts\trisk\tfake\tmissing\twork\n";
    while(in.peek()!=EOF){
        u r=read32(in);
        V<u> a(r);
        in.read((char*)a.data(),4*r);assert(in.good());
        run_trial(a,++block);
    }
    assert(block==431);
    cerr<<block<<" corpus blocks checked\n";
}
#endif
