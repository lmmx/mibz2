// Separate reconstruction of the lost singleton *count*, not the original code.
// Use the available port elimination on the singleton subsequence of Psi.
#define main original_driver
#include "pair_transport/followup/weave.cpp"
#undef main

int main(int argc, char** argv) {
    check(argc==3);
    ifstream f(argv[1],ios::binary);
    string L((istreambuf_iterator<char>(f)),{});
    int mark=stoi(argv[2]);
    auto runs=encode_runs(L);
    for(int depth:{1,2,3,7}) {
        Stats stats;
        Geometry geo(runs,stats,mark);
        auto arcs=geo.overlay();
        for(int i=1;i<depth;++i) {
            geo.refine(arcs,mark);
            arcs=geo.overlay();
        }
        int chords=0,active=0;
        auto phase=phases(geo.s,arcs,"wide",chords,active);
        Partial single;
        vector<Site> sites;
        for(int i=0;i<int(geo.s.size());++i) {
            auto [lo,y,w]=geo.s[i];
            int a=lo+((lo^phase[i])&1),b=a+2*((lo+w-a)/2);
            sites.push_back({lo,a,b,single.N,0});
            single.N+=w-(b-a);
        }
        int special=-1;
        for(auto e:arcs) {
            auto u=sites[e.u],v=sites[e.v];
            auto add=[&](int x) {
                if(x<e.x || x>=e.x+e.w) return;
                int y=e.y+(x-e.x);
                check(u.single(x));
                if(x==mark) { special=u.id(x); return; }
                if(v.single(y)) single.edges.push_back({u.id(x),v.id(y),1,1+(unsigned char)geo.jump[e.u].text[0]});
            };
            if(u.l<u.a) add(u.l);
            if(u.b<geo.s[e.u].start+geo.s[e.u].length) add(u.b);
        }
        Meter m;
        // Independent pointwise oracle, deliberately outside the construction.
        V succ(single.N,-1),pred(single.N,-1),symbol(single.N);
        for(auto e:arcs) {
            auto u=sites[e.u],v=sites[e.v];
            for(int i=0;i<e.w;++i) if(u.single(e.x+i)) {
                int x=e.x+i,y=e.y+i,s=u.id(x);
                symbol[s]=(unsigned char)L[y];
                if(x==mark || !v.single(y)) continue;
                int t=v.id(y);
                check(pred[t]==-1);
                succ[s]=t;pred[t]=s;
            }
        }
        single.eliminate(m);
        int paths=0,bytes=0,short15=0,short63=0;
        V seen(single.N);
        for(auto a:single.done) {
            auto label=single.arena.read(a.word);
            for(int j=0;j<a.w;++j) {
                int x=a.x+j;
                check(pred[x]==-1);
                for(unsigned char b:label) {
                    check(x>=0 && !seen[x] && b==symbol[x]);
                    seen[x]=1;
                    x=succ[x];
                }
                check(x==a.y+j && succ[x]==-1 && !seen[x]);
                seen[x]=1;
                ++paths;
                int length=int(label.size())+1; // chain includes its final departure
                bytes+=length; short15+=length<=15; short63+=length<=63;
            }
        }
        check(bytes==single.N);
        cout<<depth<<','<<single.N<<','<<(special>=0)<<','<<paths<<','<<m.steps<<','<<m.joins<<','<<short15<<','<<short63<<'\n';
    }
}
