// Reconstructed dense reference, not the lost original executable.
// Reuses the preserved run geometry and phase heuristic from paired-returns.
#define main paired_returns_main
#include "followup/weave.cpp"
#undef main

struct RepairResult {int affected,edits,anchors,visits,period; string output;};
RepairResult repair(const string& col,int mark,int depth,string policy) {
    int n=int(col.size()); Stats stats; stats.depth=depth;
    Geometry geo(encode_runs(col),stats,mark); auto arcs=geo.overlay();
    for(int i=1;i<depth;++i){geo.refine(arcs,mark);arcs=geo.overlay();}
    int chords=0,active=0;auto phase=phases(geo.s,arcs,policy,chords,active);
    auto expected=scan(geo.s,arcs,phase);
    V p(n),t(n),s(n),h(n,-1),used(n),g(n),inv(n),d(n),anchor(n,-1);
    string F(n,'\0'); iota(t.begin(),t.end(),0);
    for(int i=0;i<int(geo.s.size());++i){auto a=geo.s[i];
        for(int x=a.start;x<a.start+a.length;++x){p[x]=a.image+x-a.start;F[x]=col[p[x]];}
        for(int x=a.start+((a.start^phase[i])&1);x+1<a.start+a.length;x+=2){t[x]=x+1;t[x+1]=x;}
    }
    for(int x=0;x<n;++x)s[p[x]]=p[t[x]];
    int bad=0;for(int x=0;x<n;++x)bad+=s[x]!=t[x];check(bad==expected.bad);
    auto bind=[&](int x,int y){check(h[x]<0 && !used[y]);h[x]=y;used[y]=1;};
    // Shared edges and fixed points can be preserved in full.
    for(int x=0;x<n;++x) if(s[x]==t[x]) bind(x,x);
    // Remaining adjacent pair intersection graph is a disjoint union of paths.
    // Earliest available intersecting target pair is the path greedy matching.
    for(int x=0;x<n;++x) if(s[x]>x && h[x]<0){
        int keep=-1, best=n;
        for(int y:{x,s[x]}) if(t[y]!=y && !used[y] && !used[t[y]]){
            int key=min(y,t[y]); if(key<best){best=key;keep=y;}
        }
        if(keep>=0){bind(keep,keep);bind(s[keep],t[keep]);}
    }
    // Complete the remaining orbit bijections. Equal orbit counts follow from conjugacy.
    V source1,target1,source2,target2;
    for(int x=0;x<n;++x){if(h[x]<0){if(s[x]==x)source1.push_back(x);else if(s[x]>x)source2.push_back(x);}if(!used[x]){if(t[x]==x)target1.push_back(x);else if(t[x]>x)target2.push_back(x);}}
    check(source1.size()==target1.size() && source2.size()==target2.size());
    for(size_t i=0;i<source1.size();++i)bind(source1[i],target1[i]);
    for(size_t i=0;i<source2.size();++i){int x=source2[i],y=target2[i];bind(x,y);bind(s[x],t[y]);}
    int edits=0;for(int x=0;x<n;++x){check(h[x]>=0 && h[s[x]]==t[h[x]]);g[x]=h[p[x]];inv[g[x]]=x;edits+=g[x]!=p[x];}
    check(edits==expected.edits);
    V A;for(int x=0;x<n;++x){check(g[t[x]]==t[g[x]]);d[x]=inv[p[x]];if(d[x]!=x || x==mark){anchor[x]=int(A.size());A.push_back(x);}}
    // Build exact labelled first-return records under g. Only anchor-bearing cycles are needed.
    V next(A.size());vector<string> words(A.size());
    for(int i=0;i<int(A.size());++i){int x=A[i];do{words[i]+=F[x];x=g[x];}while(anchor[x]<0);next[i]=anchor[x];}
    // p=g*d; d acts on A. The g-excursion beginning at d[x] differs in its initial source label only.
    int root=anchor[mark],i=root,visits=0;string out;
    do {int j=anchor[d[A[i]]];check(j>=0);out+=F[A[i]];out.append(words[j],1,string::npos);i=next[j];check(++visits<=int(A.size()));}while(i!=root);
    int period=int(out.size());check(period>0 && period<=n);
    while(int(out.size())<n)out.append(out,0,min(int(out.size()),n-int(out.size())));
    int reference_period;check(out==direct(col,mark,reference_period) && period==reference_period);
    return {bad,edits,int(A.size()),visits,period,out};
}
int main(int argc,char**argv){
    if(argc==2 && string(argv[1])=="--self-test"){
        int count=0;for(int n=1;n<=10;++n)for(int code=0;code<(1<<n);++code){string l;for(int j=0;j<n;++j)l+=char('a'+((code>>j)&1));for(int m=0;m<n;++m)for(int dep:{1,2,3,7}){repair(l,m,dep,"wide");++count;}}
        cout<<count<<" marked column/depth cases passed\n";return 0;
    }
    if(argc!=3 && argc!=4){cerr<<"pair_transport FILE PRIMARY [wide|forest|zero|left], or --self-test\n";return 2;}
    ifstream f(argv[1],ios::binary);check(bool(f));string l(istreambuf_iterator<char>(f),{});int mark=stoi(argv[2]);string policy=argc==4?argv[3]:"wide";
    cout<<"file,depth,n,affected,edits,anchors,visits,period\n";
    for(int dep:{1,2,3,7}){auto r=repair(l,mark,dep,policy);cout<<argv[1]<<','<<dep<<','<<l.size()<<','<<r.affected<<','<<r.edits<<','<<r.anchors<<','<<r.visits<<','<<r.period<<'\n';}
}
