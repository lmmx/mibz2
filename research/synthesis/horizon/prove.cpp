#include "symbolic.hpp"
using namespace stable;
using diag::Dense;
using diag::Bytes;

struct Check {
    int raw,words,live=0,vanish=0,changing=0,varymass=0,zero=0,labels=0;
    Check(const Column& c,const Front& t,const Cert& z,const Fold& h,const vector<Wire>& rest,const Bytes* expected){
        int n=c.n,m=t.r.size();
        auto& s=h.s;
        vector<Wire> all=t.r;all.insert(all.end(),rest.begin(),rest.end());
        array<int,257> late{},base{};
        array<vector<int>,256> bucket;
        for(int i=m;i<int(all.size());i++){
            auto v=all[i];late[v.a+1]+=v.w;bucket[v.a].push_back(i);
        }
        partial_sum(late.begin(),late.end(),late.begin());
        assert(late[256]+t.n==n);
        vector<int> id,width,position,level=h.level,parent=s.parent;
        vector<bool> used(m);
        for(auto v:h.gaps){
            int w=v.len(late);
            id.push_back(v.at);width.push_back(w);position.push_back(-1);
            if(w>0){++live;if(v.changing()){++changing;varymass+=w;}used[v.at]=true;}
            else {assert(w==0&&v.changing());vanish++;}
        }
        labels=count(used.begin(),used.end(),true);
        vector<int> x=h.orderX,y;
        int prefix=id.size();
        for(int i=m;i<int(all.size());i++){
            x.push_back(id.size());id.push_back(i);width.push_back(all[i].w);
            position.push_back(-1);level.push_back(1);parent.push_back(-1);
        }
        for(int a=0;a<256;a++){
            y.insert(y.end(),h.orderY.begin()+h.bucket[a],h.orderY.begin()+h.bucket[a+1]);
            for(int i:bucket[a])y.push_back(prefix+i-m);
        }
        raw=n-s.weight;
        int k=0;
        vector<int> src(id.size(),-1);
        for(int j:y){assert(position[j]<0);position[j]=k;k+=width[j];}
        assert(k==raw);
        vector<int> link(raw),owner(raw);
        k=0;int mark=-1;
        for(int j:x){
            int i=id[j],w=width[j];
            assert(src[j]<0&&position[j]>=0);src[j]=k;
            if(all[i].x==t.p){
                assert(w==1&&parent[i]<0&&mark<0);
                mark=k;
            }
            for(int u=0;u<w;u++){link[k]=position[j]+u;owner[k]=i;++k;}
        }
        assert(k==raw&&mark>=0);
        words=int(id.size())-vanish;
        // Everything below is an independent oracle or replay.
        for(auto v:all)base[v.a+1]+=v.w;
        partial_sum(base.begin(),base.end(),base.begin());
        vector<int> old(n),rank(n),psi(n);
        for(int i=0;i<int(all.size());i++){
            auto v=all[i];
            if(i<m)assert(base[v.a]==z.y[i].l+late[v.a]);
            for(int u=v.x;u<v.x+v.w;u++){
                old[u]=base[v.a]++;psi[old[u]]=u;
                if(parent[i]>=0)rank[i<m&&s.side[i]==1?old[u]:u]=-1;
            }
        }
        int j=0;
        for(int i=0;i<n;i++)if(rank[i]>=0)rank[i]=j++;
        assert(j==raw&&mark==rank[t.p]);
        // Each surviving slot follows exactly its named path to
        // the next survivor. Check every old coordinate too.
        int steps=0;
        for(int u=0;u<n;u++)if(rank[u]>=0){
            int t=rank[u],v=u,a=owner[t];
            bool back=a<m&&s.side[a]==2;
            if(back){
                int d=level[a];
                for(int i=0;i<d;i++)v=old[v];
                assert(rank[v]==link[t]);
            }
            for(int i=a;i>=0;i=parent[i]){
                if(back)v=psi[v];
                assert(all[i].x<=v&&v<all[i].x+all[i].w);
                if(!back)v=old[v];
                steps++;
            }
            assert(back?v==u:rank[v]==link[t]);
        }
        assert(steps==n);
        if(!expected)return;
        // Deliver using only the new permutation and path labels,
        // with an ordinary raw buffer and a dense RLE1 pass here.
        Bytes words(n),out;
        j=mark;k=n;int visits=0;
        do{
            int a=owner[j];
            bool back=a<m&&s.side[a]==2;
            int b=k-level[a];assert(b>=0);
            int p=back?b:k-1;
            for(int i=a;i>=0;i=parent[i]){words[p]=Byte(all[i].a);p+=back?1:-1;}
            k=b;j=link[j];visits++;
        }while(j!=mark);
        assert(!k&&visits==raw);
        int last=-1,w=0;
        for(int letter:words){
            if(w==4){out.insert(out.end(),letter,Byte(last));last=-1;w=0;}
            else {w=last==letter?w+1:1;out.push_back(letter);last=letter;}
        }
        assert(w!=4&&out==*expected&&diag::crc(out)==c.crc);
    }
};
long long tests=0,point=0,lost=0,vars=0,minor=0,eliminated=0,mixed=0;
void run(const Column& c,int j,int cap,bool ties=false,int block=-1,int h=0,const Bytes* expected=nullptr){
    Front t;t.p=c.primary;t.cap=cap;t.a0=256;
    vector<Wire> rest;
    for(int i=0;i<int(c.runs.size());i++){
        auto v=c.runs[i];
        t.a0=min(t.a0,v.symbol);
        auto add=[&](int a,int w){
            if(!w)return;
            if(i<j)t.append(v.symbol,w);else rest.push_back({a,w,v.symbol});
        };
        int r=v.source+v.len;
        if(v.source<=c.primary&&c.primary<r){
            add(v.source,c.primary-v.source);add(c.primary,1);add(c.primary+1,r-c.primary-1);
        }else add(v.source,v.len);
    }
    // Plan choices have no argument giving the final histogram,
    // letter order in the suffix, or actual number of late rows.
    Cert z(t);
    Choice s(z,0,ties);
    Fold v(z,s);
    Check e(c,t,z,v,rest,expected);
    if(!expected){
        assert(s.bruteforce()==s.weight);
        ++tests;point+=c.n;lost+=s.all-s.weight;vars+=v.vars;minor+=e.vanish;eliminated+=s.weight;
        mixed+=s.both;
        return;
    }
    Choice f(z,1,ties),b(z,2,ties),a(z,3,ties);
    int inc=0,both=0;
    for(int i=0;i<s.n;i++)if(s.parent[i]>=0){
        if(t.r[i].a!=t.a0)++inc;
        if(s.parent[s.parent[i]]>=0)++both;
    }
    cout<<block<<','<<h<<','<<c.n<<','<<c.runs.size()<<','<<s.n<<','<<cap-t.n<<','<<rest.size()<<','<<s.potential<<','<<s.both<<','<<s.all<<','<<f.weight<<','<<b.weight<<','<<s.weight<<','<<s.selected<<','<<s.F<<','<<s.B<<','<<inc<<','<<both<<','<<a.conflicts<<','<<a.frames<<','<<v.parents<<','<<v.gaps.size()<<','<<v.vars<<','<<v.extra<<','<<v.depth<<','<<e.changing<<','<<e.varymass<<','<<e.vanish<<','<<e.labels<<','<<e.raw<<','<<e.words<<'\n';
}
int main(int argc,char** argv){
    if(argc==1){
        diag::synthetic([](const Column& c){
            int n=c.runs.size();
            for(int j=0;j<=n;j++)for(int cap:{c.n,c.n+1})run(c,j,cap);
        });
        mt19937 rng(77121);
        for(int i=0;i<7500;i++){
            Bytes a;
            int r=2+rng()%15;
            for(int j=0;j<r;j++)a.insert(a.end(),1+rng()%16,Byte(rng()%6));
            auto c=diag::from(a,rng()%a.size());
            run(c,c.runs.size()-1,c.n+rng()%10);
            run(c,c.runs.size(),c.n);
        }
        cout<<tests<<" instances "<<point<<" rows "<<vars<<" changing widths "<<minor<<" zero "<<eliminated<<" removed "<<lost<<" loss "<<mixed<<" dual\n";
    }else{
        cout<<"block,h,n,R,prefix,delta,late,potential,dual,all,Fonly,Bonly,removed,selected,F,B,nonmin,chain,mixed,frame,parents,gaps,variable,inside,depth,active,variablemass,vanish,labels,residual,arrows\n";
        for(int i=0;i<(argc>2?stoi(argv[2]):431);i++){
            auto stem=diag::stem(argv[1],i);
            auto c=diag::read(stem);auto d=diag::file(stem+".block");d.erase(d.begin(),d.begin()+4);
            int n=c.runs.size();
            for(int h:{1000,256,-1,-2,-3}){
                int j=n;
                if(h==-1)j--;
                if(h>0){
                    j=0;
                    while(j<n&&900000-c.runs[j].source>h)j++;
                    if(j==n)j=0;
                }
                run(c,j,h<=-2?c.n:900000,h==-3,i,h,&d);
            }
            cout.flush();
        }
    }
}
