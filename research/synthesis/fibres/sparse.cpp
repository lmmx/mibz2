#include "render.hpp"
#include <set>
using namespace fibre;
using std::cout;
// A separate respondent for each full block. The receiver never gets
// either graph. This is a measurement of the queries, not an index.
struct Source {
    const Truth &a,&b;
    vector<int> x,y;
    Source(const Truth& l,const Truth& r):a(l),b(r),x(l.n),y(l.n){
        for(int i=0;i<a.n;i++){x.at(a.edge[i])=i;y.at(b.edge[i])=i;}
    }
    int primary()const{int q=a.edge[a.p];assert(q==b.edge[b.p]);return q;}
    bool before(int f,int t)const{
        bool h=x[f]<t;assert(h==(y[f]<t));return h;
    }
    int follow(int f)const{assert(x[f]==y[f]);return x[f];}
};
struct Charge {
    int endpoint=0,probe=0,owner=0,bit=0,paths=0,follow=0,front=0,open=0;
    std::set<std::pair<int,int>> tests;
};
struct Seal {
    const Source& source;
    Prepare& v;
    Charge q;
    int actual(int y)const{return y==v.pred[v.p]?v.p:v.next[y];}
    bool test(int y,int t){
        q.probe++;
        int x=actual(y);
        if(x>=0)return x<t;
        int i=v.owner[y];assert(i>=0);auto& a=v.tiles[i];q.owner++;
        if(a.end<=t)return true;
        if(a.begin>=t)return false;
        q.bit++;q.tests.emplace(y,t);
        return source.before(y,t);
    }
    int G(int a,int t){
        q.endpoint++;
        int l=v.c[a],r=v.c[a+1];assert(l<=t&&t<=r);
        while(l<r){
            int m=(l+r)/2;
            if(test(m,t))l=m+1;else r=m;
        }
        return l;
    }
    int advance(int y){
        q.follow++;
        int x=actual(y);
        if(x>=0)return x;
        x=source.follow(y);
        q.open++;v.z.asked++;
        assert(x!=v.p&&v.pred[x]<0);
        v.pred[x]=y;v.next[y]=x;
        return x;
    }
    void settle(){
        if(v.pred[v.p]<0){
            v.pred[v.p]=source.primary();q.front++;v.z.asked++;
        }
        for(int a=0;a<256;a++){
            int l=v.c[a],r=v.c[a+1];
            for(int i=1;i<=3&&l<r;i++){
                l=G(a,l);r=G(a,r);
            }
            for(int i=l;i<r;i++){
                ++q.paths;
                int c=i;
                for(int j=0;j<4;j++){
                    assert(v.F[c]==a);
                    c=advance(c);
                }
            }
        }
    }
};
void same(const Block& b,const Block& f,const Tape& v,const Tape& a,int w){
    assert(b.which==f.which&&b.p==f.p&&b.alpha==f.alpha&&b.pos==f.pos&&b.trees.size()==f.trees.size());
    for(int i=0;i<int(b.trees.size());i++)assert(b.trees[i].lengths==f.trees[i].lengths);
    assert(v.leading==a.leading&&v.items.size()==a.items.size());
    for(int i=0;i<int(b.code.size());i++)if(b.code[i]!=f.code[i])assert(std::min(b.code[i],f.code[i])>=2);
    v.walk(b,w,true,[&](int k,const Record& r,const int* rank){
        int alt[W];
        for(int i=k;i<k+r.n;i++){
            assert(v.items[i].i==a.items[i].i&&v.items[i].w==a.items[i].w);
            alt[i-k]=a.items[i].r;
        }
        auto x=r.evaluate(rank),y=r.evaluate(alt);
        assert(x.d==y.d&&x.order==y.order&&x.H==y.H);
    });
}
int main(int ac,char**av){
    assert(ac>=4);
    cout<<"block,width,base_unknown,thresholds,bisections,owner,one_bit,different_tests,quartets,steps,open,primary,unknown,pieces,table,bytes,long32,long128,long512,different_edges,different_bytes\n";
    for(int i=0;i<431;i++){
        Block b(av[1],i),f(av[2],i);Tape v(b),a(f);
        Truth x(stem(av[1],i)),y(stem(av[2],i));
        assert(x.n==y.n&&x.p==y.p&&x.checksum==y.checksum&&x.wanted.size()==y.wanted.size());
        int diff=0,chars=0;
        for(int j=0;j<x.n;j++)diff+=x.edge[j]!=y.edge[j];
        for(size_t j=0;j<x.wanted.size();j++)chars+=x.wanted[j]!=y.wanted[j];
        Source source(x,y);
        for(int j=3;j<ac;j++){
            int w=atoi(av[j]);
            same(b,f,v,a,w);
            Prepare s(b,v,w);
            Seal proof{source,s,{}};
            proof.settle();
            auto& q=proof.q;
            Bytes pool;vector<Slice> parts;
            s.render(pool,parts);
            // Save receiver state before opening either completion.
            auto next=s.next,pred=s.pred;auto saved=s.z;
            s.verify(x,pool,parts);
            s.next.swap(next);s.pred.swap(pred);s.z=saved;
            for(auto& t:s.tiles)t.guard=false;
            s.verify(y,pool,parts);
            auto& z=s.z;
            cout<<i<<","<<w<<","<<z.arcs<<","<<q.endpoint<<","<<q.probe<<","<<q.owner<<","<<q.bit<<","<<q.tests.size()<<","<<q.paths<<","<<q.follow<<","<<q.open<<","<<q.front<<","<<z.unknown<<","<<z.pieces<<","<<z.table<<","<<z.bytes<<","<<z.sp32<<","<<z.sp128<<","<<z.sp512<<","<<diff<<","<<chars<<"\n";
        }
        cout.flush();
    }
}
