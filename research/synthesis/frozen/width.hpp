#pragma once
#include "core.hpp"
namespace frozen {
struct Cost {
    int init=0,groups=0,merged=0,straight=0,join=0,fork=0,dead=0,chains=0;
    int price=0,order=0,longest=0,unit=0,mono=0,one=0,narrow=0,floor=0;
    int again=0,cross=0,edge=0,mass=0,stage=0,stored=0;
};
// A vertex with a single L incidence is stored at the corresponding
// original edge, naming its other list. Negative first index denotes
// a single incidence on that other list too. A single F incidence is
// either a chain start or the continuation of an L singleton.
struct Socket {int first=0,word=0;};
struct Width {
    const Initial& in;
    const vector<Strip> &l,&f;
    vector<Socket> enter,leave;
    vector<Vertex> survivor;
    Book book;
    Cost b;
    int current;
    explicit Width(const Initial& u):in(u),l(u.a[0].list),f(u.a[1].list),
        enter(u.number.size()),leave(u.number.size()),current(u.n+1){}
    void retain(int i,int j,int width,int word){
        survivor.push_back({l[i].x,f[j].x,width,word});b.mass+=width;
    }
    void component(int i,int j,int width,int word,bool ls,bool fs){
        ++b.groups;b.one+=width==1;
        assert(width<current||(!ls&&!fs));
        if(!ls&&!fs){++b.dead;retain(i,j,width,word);return;}
        if(ls){
            assert(!enter[i].word);
            enter[i]={fs?~j:j,word};
        }
        if(fs){
            int e=in.number[j];assert(!leave[e].word);
            leave[e]={i,ls?-1:word};
        }
        b.straight+=ls&&fs;b.fork+=ls&&!fs;b.join+=fs&&!ls;
    }
    // Two unforked slices. Their start indices and total width are
    // enough for the whole intersection, even after repeated joins.
    void intersect(int i,int j,int width,int word){
        int x=l[i].x,y=f[j].x;
        int a=i+1,c=j+1,t=0;
        for(;;){
            int u=l[a].x-x,v=f[c].x-y;++b.cross;
            if(u==v){
                component(i,j,u-t,word,a==i+1,c==j+1);
                if(u==width)return;
                ++b.price;t=u;i=a;j=c;
            }
            a+=u<=v;c+=v<=u;
        }
    }
    void chain(int first,int right,int word,bool ls){
        ++b.chains;
        int k=1;
        while(right<0){
            int e=in.number[~right];auto q=enter[e];
            if(!q.word||l[e].x==in.p)break;
            right=q.first;
            word=book.pair(word,q.word);
            ++b.merged;++k;
            b.unit+=current==1;
        }
        b.longest=std::max(b.longest,k);
        if(k>1)b.mono+=current==1;
        if(ls||right<0)retain(first,right<0?~right:right,current,word);
        else{
            ++b.again;
            intersect(first,right,current,word);
        }
    }
    bool run(){
        int i=0,j=0;
        for(auto v:in.v){
            intersect(i,j,v.w,v.word);
            while(l[i].x<v.l+v.w)++i;
            while(f[j].x<v.f+v.w)++j;
        }
        b.init=b.groups;
        int r=enter.size();
        vector<int> outgoing(r),next(r),bucket;
        int longest=0;
        for(int e=0;e<r;e++)longest=std::max(longest,l[e+1].x-l[e].x);
        vector<int> head(longest+1,-1);
        for(int e=0;e<r;e++){
            int w=l[e+1].x-l[e].x;
            if(head[w]<0)bucket.push_back(w);
            next[e]=head[w];head[w]=e;
        }
        std::sort(bucket.rbegin(),bucket.rend());
        for(int h=0;h<r;h++)outgoing[in.number[h]]=h;
        b.order=bucket.size();
        for(int w:bucket){
            current=w;
            for(int e=head[w];e>=0;e=next[e]){
                auto a=enter[e],c=leave[e];
                if(c.word>0)chain(c.first,~outgoing[e],c.word,false);
                if(a.word&&(!c.word||l[e].x==in.p))chain(e,a.first,a.word,true);
            }
        }
        b.edge=r-b.merged;
        b.stored=survivor.size();
        return b.stored==int(in.v.size())+b.price-b.merged;
    }
    void pass(Network& h){
        h.words=std::move(book);
        h.b.edges=b.edge;h.b.paths=h.b.price=b.price;
        h.b.slots=b.mass;h.b.joined=b.merged;
        for(auto z:survivor)h.start(z);
        h.unpaid();
    }
};
}
