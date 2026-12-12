#pragma once
#include "windows.hpp"
namespace fibre {
// All projection calls pass the anonymous action and slot restrictions,
// not the actual ranks. Optional disclosure below gives real arcs on demand.
template<class F>
void supply(const Block& b,const Tape& v,int win,F f){
    v.walk(b,win,true,[&](int,const Record& r,const int* rank){
        auto a=r.evaluate(rank);
        f(r,a);
    });
}
struct Binding {
    int name[256],total[256]={};
    explicit Binding(const Block& b,const Tape& v){
        std::iota(name,name+256,0);std::copy(b.alpha.begin(),b.alpha.end(),name);
        total[name[0]]=v.leading;
    }
    void consume(const Action& a){
        int q[W],hi=-1;bool used[256]={};
        for(int i=a.d-1;i>=0;i--){
            int r=a.order[i];
            q[i]=name[r];
            total[q[i]]+=a.H[r];
            used[r]=true;
            hi=std::max(hi,r);
        }
        int j=hi;
        for(int i=hi;i>=0;i--)if(!used[i])name[j--]=name[i];
        assert(j+1==a.d);
        for(int i=0;i<a.d;i++)name[i]=q[i];
    }
};
struct Truth {
    vector<int> edge;
    int n,p;
    Bytes wanted;
    uint32_t checksum;
    explicit Truth(const string& path){
        Column c=read(path);
        edge.resize(n=c.n);p=c.primary;
        for(auto& r:c.runs)for(int i=0;i<r.len;i++)edge[r.source+i]=r.dest+i;
        wanted=file(path+".block");
        wanted.erase(wanted.begin(),wanted.begin()+4);
        auto bits=file(path+".coded");Reader r{bits,80};checksum=r.read(32);
        assert(crc(wanted)==checksum);
    }
};
struct Open {
    int begin,end; // interval of the entire observable window
    long double info;
    bool equal=false,guard=false;
};
struct Slice {int x,end,start,n,raw;};
inline int look(int n){return n-64*std::max(0,n/64-1);}
struct Price {
    Cost cost;
    long long calls=0,unsafe=0,leak=0,arcs=0,asked=0,unknown=0,pieces=0,table=0,rows=0,bytes=0,sp32=0,sp128=0,sp512=0,shortest=1000000,longest=0,body=0;
    long double full=0,held=0;
    void show(std::ostream& o)const{
        o<<calls<<","<<unsafe<<","<<leak<<","<<double(full)<<","<<double(held)<<","<<arcs<<","<<asked<<","<<unknown<<","<<pieces<<","<<table<<","<<rows<<","<<bytes<<","<<sp32<<","<<sp128<<","<<sp512<<","<<shortest<<","<<longest<<","<<body<<","<<cost.nodes;
    }
};
struct Prepare {
    int p,n;
    Cuts c{};
    vector<Open> tiles;
    vector<int> pred,next,owner;
    Bytes F;
    Price z;
    Prepare(const Block& b,const Tape& v,int w){
        p=b.p;
        Binding j(b,v);
        supply(b,v,w,[&](const Record&,const Action& a){j.consume(a);});
        for(int i=0;i<256;i++){
            c[i+1]=c[i]+j.total[i];
            F.insert(F.end(),j.total[i],i);
        }
        n=c[256];
        assert(n>0&&0<=p&&p<n);
        pred.assign(n,-1);next.assign(n,-1);owner.assign(n,-1);
        Binding u(b,v);
        int x=0;
        for(;x<v.leading;x++)pred[x]=c[b.alpha.front()]+x;
        supply(b,v,w,[&](const Record& r,const Action& a){
            int at[W];Agree eq[W];bool warn[W]={};int begin=x;
            for(int i=0;i<r.n;i++){at[i]=x;x+=r.slots[i].width;}
            auto cnt=r.reverse(a,z.cost,[&](int i,Label y){
                eq[i].see(y);
                int h=u.name[y.a];
                warn[i]|=at[i]<c[h+1]&&c[h]<at[i]+r.slots[i].width;
            });
            bool unsafe=false;
            for(int i=0;i<r.n;i++){
                int sz=r.slots[i].width;
                if(eq[i].stable()){
                    int h=u.name[eq[i].a],f=c[h]+u.total[h]+eq[i].h;
                    for(int d=0;d<sz;d++)pred[at[i]+d]=f+d;
                }else{
                    z.arcs+=sz;
                    unsafe|=warn[i];
                }
            }
            if(cnt>1){
                unsafe|=begin<=p&&p<x;
                // Every touched F interval is fixed even when its
                // correspondence with L positions in this tile is not.
                for(int i=0;i<a.d;i++){
                    int h=u.name[a.order[i]],f=c[h]+u.total[h];
                    std::fill_n(owner.begin()+f,a.H[a.order[i]],int(tiles.size()));
                }
                long double nb=std::log2((long double)cnt);
                tiles.push_back({begin,x,nb,unsafe,false});z.full+=nb;
            }
            u.consume(a);
        });
        assert(x==n);
        z.calls=tiles.size();z.rows=n;
        for(int i=0;i<n;i++)if(i!=p&&pred[i]>=0){
            assert(next[pred[i]]==-1);next[pred[i]]=i;
        }
    }
    void disclose(Open& t,const Truth& g,bool early){
        assert(!t.guard);
        for(int x=t.begin;x<t.end;x++){
            if(pred[x]!=-1)continue;
            int f=pred[x]=g.edge[x];
            if(x!=p){assert(next[f]==-1);next[f]=x;}
            if(early)z.asked++;else z.unknown++;
        }
        t.guard=true;
    }
    void guard(const Truth& g){
        // No equal-letter seam may remain. The primary itself is a cut.
        for(auto& t:tiles)if(t.equal){z.unsafe++;disclose(t,g,true);}
        assert(pred[p]>=0);
        // An unresolved outgoing arc cannot be the one carrying a
        // quartet into a count. Disclose those whole windows.
        for(int y=0;y<n;y++){
            if(next[y]>=0||y==pred[p])continue;
            int u=y;
            for(int j=0;j<3;j++){
                if(u==p||pred[u]<0||F[pred[u]]!=F[y]){u=-1;break;}
                u=pred[u];
            }
            if(u>=0){
                int j=owner[y];
                assert(j>=0);
                disclose(tiles[j],g,true);z.leak++;
            }
        }
        for(auto& t:tiles)if(!t.guard)z.held+=t.info;
    }
    // Renderer receives neither truth nor representatives.
    void render(Bytes& pool,vector<Slice>& parts){
        int used=0;pool.reserve(n+1024);
        for(int x=0;x<n;x++)if(x==p||pred[x]<0){
            int start=pool.size(),y=x,a=-1,k=0,d=0,tail=-1;
            while(y!=-1){
                assert(++used<=n);
                int s=F[y];++d;
                if(k==4){
                    pool.insert(pool.end(),s,a);k=0;
                }else{
                    k=(a==s?k:0)+1;
                    pool.push_back(s); a=s;
                }
                tail=y;y=next[y];
            }
            if(k==4)throw std::runtime_error("unfinished count");
            long long m=int(pool.size())-start;
            z.shortest=std::min(z.shortest,m);z.longest=std::max(z.longest,m);
            z.pieces++;z.table+=look(m);z.body+=m/64;
            z.sp32+=m*(m>=32);z.sp128+=m*(m>=128);z.sp512+=m*(m>=512);
            parts.push_back({x,tail,start,int(m),d});
        }
        assert(used==n);
        z.bytes=pool.size();
    }
    void verify(const Truth& g,const Bytes& pool,const vector<Slice>& parts){
        for(auto& t:tiles)if(!t.guard)disclose(t,g,false);
        assert(z.asked+z.unknown==z.arcs&&z.unknown+1==z.pieces);
        assert(g.edge==pred&&g.n==n&&g.p==p&&pool.size()==g.wanted.size());
        vector<int> id(n,-1);
        for(int i=0;i<int(parts.size());i++)id.at(parts[i].x)=i;
        Bytes result;
        int x=p;
        for(size_t k=0;k<parts.size();k++){
            const auto& s=parts.at(id.at(x));id[x]=-1;
            result.insert(result.end(),pool.begin()+s.start,pool.begin()+s.start+s.n);
            x=next[s.end];
        }
        assert(x==-1&&g.wanted==result&&crc(result)==g.checksum);
    }
};
}
