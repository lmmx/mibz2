#pragma once
#include "layout.hpp"
namespace markers {
struct Step {int a,w;};
struct Node {
    int child[3]={0,0,0};
    int w=0;
    vector<Step> edges;
};
struct Writer {
    vector<Node> trie;
    Column c;
    int saved=0,built=0,root=0;
    explicit Writer(int mark){
        c.primary=mark;c.n=0;trie.emplace_back();
    }
    int child(int u,int bit){
        int v=trie[u].child[bit-1];
        if(!v){v=trie.size();trie[u].child[bit-1]=v;trie.emplace_back();}
        return v;
    }
    void emit(int u,int y,int width){
        if(!width)return;
        auto& t=trie[u];t.w+=width;
        if(t.edges.empty()||t.edges.back().a!=y)t.edges.push_back({y,width});
        else t.edges.back().w+=width;
        ++built;
    }
    void put(int y,int width){
        if(!width)return;
        if(!c.runs.empty()&&c.runs.back().symbol==y)c.runs.back().len+=width;
        else c.runs.push_back({c.n,0,width,y});
        c.n+=width;++saved;
    }
    // Traverse by prefix. Arrows of LF on these nodes prepend a
    // digit. Their order is lexical even with variable term lengths.
    void generate(int u,int layer){
        auto& z=trie[u];
        if(z.w){
            if(!layer)put(z.edges.empty()?0:4,z.w);
            else for(auto a:z.edges)put(a.a,a.w);
        }
        for(int j:z.child)if(j)generate(j,layer);
    }
    void delay(int pad,int stop,const vector<int>& d){
        int n=d.size();
        for(int i=0;i<n;i++){
            put(pad,d[i]);put(stop,1);put(pad,n-i-1-d[i]);
        }
        put(pad-1,n*(n-1)/2);
    }
    void finish(const Route& r){
        generate(0,0);generate(0,1);
        assert(c.n==r.letters);
        delay(7,8,r.first);
        delay(10,2,r.second);
        auto y=counts(c);
        for(auto& u:c.runs){u.dest=y[u.symbol];y[u.symbol]+=u.len;}
        assert(c.n==r.letters+2*r.a.m*r.a.m);
    }
};
struct Mass {
    int w=0,id=2000000000;
    void add(int k,int pos){w+=k;id=std::min(id,pos);}
};
struct Summary {std::array<Mass,6> v;};
struct Make {
    const Physical& a;const Route& r;
    int len=0,printed=0;
    explicit Make(const Route& p):a(p.a),r(p),len(2*a.b+1){}
    // Unary suffix U^h F, before prepending its delimiter.
    void stems(Writer& z)const{
        for(auto v:r.jobs)z.emit(0,v.f?5:1,v.w);
        vector<int> ids(len*2),amount(len);
        int p=0;
        for(int i=0;i<len;i++){
            for(int f:{0,1})ids[2*i+f]=z.child(p,f+1);
            p=z.child(p,3);
        }
        for(int t=0;t<int(a.order.size());t++){
            for(int f:{0,1}){
                int total=0;
                std::fill(amount.begin(),amount.end(),0);
                for(int j=r.starts[t];j<r.starts[t+1];j++){
                    auto x=r.jobs[j];if(x.f!=f)continue;
                    amount[x.r]+=x.w;total+=x.w;
                }
                auto y=a.order[t];bool rev=y.side==1&&y.k==a.q;
                for(int i=0;i<len;i++){
                    int u=ids[2*i+f],w=amount[i];total-=w;
                    if(rev){z.emit(u,3,total);z.emit(u,1,w);}
                    else{z.emit(u,1,w);z.emit(u,3,total);}
                }
                assert(!total);
            }
        }
    }
    void build(Writer& z,bool slow=false){
        stems(z);int n=a.cells;
        vector<Summary> v(2*n*len*2);
        auto at=[&](int i,int j,int e,int f)->Summary&{
            return v[(i+j)*len*2+e*2+f];
        };
        for(int j=0;j<int(a.order.size());j++){
            int slot=a.order[j].channel;
            for(int k=r.starts[j];k<r.starts[j+1];k++){
                auto x=r.jobs[k];
                at(n,x.key,x.r,x.f).v[slot].add(x.w,x.source);
            }
        }
        for(int h=n/2;h;h/=2)for(int j=0;j<h;j++)for(int e=0;e<len;e++)for(int f:{0,1}){
            for(int i=0;i<6;i++){
                for(int y:{j,h+j}){
                    auto p=at(h*2,y,e,f).v[i];
                    at(h,j,e,f).v[i].add(p.w,p.id);
                }
            }
        }
        auto visit=[&](auto self,int p,int h,int j)->void{
            int u=z.child(p,1);
            for(int e=0;e<len;e++){
                for(int f:{0,1}){
                    int id=z.child(u,f+1);
                    if(h==n){
                        for(auto x:at(h,j,e,f).v)z.trie[id].w+=x.w;
                    }else if(slow){
                        for(auto x:r.jobs)if((x.key&(h-1))==j&&x.r==e&&x.f==f)
                            z.emit(id,(x.key&h)?3:1,x.w);
                    }else{
                        for(int s=0;s<6;s++){
                            auto l=at(h*2,j,e,f).v[s],b=at(h*2,h+j,e,f).v[s];
                            if(!l.w&&!b.w)continue;
                            ++printed;
                            if(l.id<b.id){z.emit(id,1,l.w);z.emit(id,3,b.w);}
                            else{z.emit(id,3,b.w);z.emit(id,1,l.w);}
                        }
                    }
                }
                u=z.child(u,3);
            }
            if(h<n){
                self(self,z.child(p,1),h*2,j*2);
                self(self,z.child(p,3),h*2,j*2+1);
            }
        };
        visit(visit,0,1,0);
        z.finish(r);
    }
};
}
