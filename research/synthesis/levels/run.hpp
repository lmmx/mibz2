#pragma once
#include "compile.hpp"
namespace levels {
struct Bill {
    int step=0,unit=0,simple=0,equal=0,peak=0,pass=0,split=0,opposite=0;
    int clip=0,left=0,moved=0,initial=0,old=0,skips=0,farthest=0,words=0;
    int active=0,largest=0,vol=0,free=0,ties=0;
};
struct Edge {int next,mate,w,word;bool dir;};
struct Cursor {int first=-1,held=-1;};
struct Band {int l,f,w,word;};
struct Links {
    const Program& p;
    vector<Edge> a[2];
    Book book;
    Cursor input,output[256];
    int n,m=0;
    bool dir=false;
    Bill b;
    explicit Links(const Program& t):p(t),n(t.n){
        for(int c=255;c>=0;c--){
            int w=p.letter[c].sum(N);
            if(!w)continue;
            int j=a[0].size();
            a[0].push_back({input.first,j,w,c+1,dir});
            a[1].push_back({-1,j,w,0,dir});
            input.first=output[c].first=j;m+=w;
        }
        b.initial=b.active=a[0].size();
        b.peak=b.active;assert(m==n);
    }
    // Retain k at the front of the present stack. If the opposite
    // occurrence has been set aside its front is at the other end.
    void split(int s,int i,int k){
        int j=a[s][i].mate;
        auto x=a[s][i],y=a[!s][j];
        assert(x.w==y.w&&x.dir==dir&&y.mate==i&&k>0&&x.w>k);
        int r=a[s].size(),w=x.w-k;
        ++b.split;b.peak=std::max(b.peak,++b.active);
        a[s][i].next=a[!s][j].next=r;
        a[s][i].w=k;x.w=w;
        if(y.dir==dir){
            a[!s][j].w=k;y.w=w;x.mate=y.mate=r;
        }else{
            ++b.opposite;
            a[!s][j].w=w;y.w=k;
            a[s][i].mate=a[!s][j].mate=r;
            // x.mate=j and y.mate=i now address the other handles.
        }
        a[s].push_back(x);a[!s].push_back(y);
    }
    void move(int s,Cursor& c){
        int i=c.first;auto& x=a[s][i];
        assert(x.dir==dir);x.dir=!dir;
        c.first=x.next;x.next=c.held;c.held=i;
    }
    void skip(int s,Cursor& c,int k){
        int d=0;
        while(k){
            assert(c.first>=0);
            int w=a[s][c.first].w;
            if(k<w){split(s,c.first,k);++b.clip;w=k;}
            move(s,c);k-=w;++b.moved;++d;
        }
        b.skips+=d>0;b.farthest=std::max(b.farthest,d);
    }
    bool action(int c,int w,int l,int f){
        auto& out=output[c];
        skip(0,input,l);skip(1,out,f);
        auto& L=a[0];auto& F=a[1];
        int start=b.step;
        while(w){
            int i=out.first,j=input.first;
            assert(i>=0&&j>=0);
            int u=F[i].mate,v=L[j].mate;
            if(u==j)return false;
            int x=F[i].w,y=L[j].w;
            assert(L[u].w==x&&F[v].w==y);
            int k=std::min({x,y,w});
            if(x>k)split(1,i,k);
            if(y>k)split(0,j,k);
            u=F[i].mate;v=L[j].mate;
            assert(L[u].w==k&&F[v].w==k);
            ++b.step;b.unit+=k==1;b.equal+=x==y&&x<=w;
            int z=book.pair(L[u].word,L[j].word);
            b.words=std::max(b.words,book.len(z));
            L[u].mate=v;F[v].mate=u;L[u].word=z;
            input.first=L[j].next;out.first=F[i].next;
            m-=k;w-=k;--b.active;
        }
        b.simple+=b.step==start+1;b.largest=std::max(b.largest,b.step-start);
        return true;
    }
    void flip(int s,Cursor& t){
        while(t.first>=0){move(s,t);++b.left;}
        t.first=t.held;t.held=-1;
    }
    bool stage(int h){
        auto& q=p.ops[h];assert(!q.empty());++b.pass;b.old+=b.active;
        if(!dir){
            for(auto e:q)if(!action(e.a,e.w,e.l,e.f))return false;
        }else{
            int l=p.stream.left(h);
            int f[256];
            for(int c=0;c<256;c++)f[c]=p.letter[c].left(h);
            for(int i=int(q.size())-1;i>=0;i--){
                auto e=q[i];
                if(!action(e.a,e.w,l,f[e.a]))return false;
                l=e.l;f[e.a]=e.f;
            }
        }
        flip(0,input);
        for(auto& u:output)flip(1,u);
        dir=!dir;
        assert(b.active==b.initial+b.split-b.step);
        return true;
    }
    bool run(){
        for(int i=N-1;i>=0;i--)if(!p.ops[i].empty()&&!stage(i))return false;
        assert(p.m==m);return true;
    }
    vector<Band> bands()const{
        auto& l=a[0];auto& f=a[1];
        vector<int> addr(l.size(),-1);
        vector<Band> bnd;
        int i=dir?m:0;
        for(int j=0;j<256;j++){
            int c=dir?255-j:j;
            for(int k=output[c].first;k>=0;k=f[k].next){
                auto z=f[k];
                assert(z.dir==dir&&addr[z.mate]<0);
                if(dir)i-=z.w;
                addr[z.mate]=i;
                if(!dir)i+=z.w;
            }
        }
        assert(i==(dir?0:m));
        int j=dir?m:0;
        for(int k=input.first;k>=0;k=l[k].next){
            auto z=l[k];
            assert(z.dir==dir&&addr[k]>=0&&f[z.mate].mate==k&&f[z.mate].w==z.w);
            if(dir)j-=z.w;
            bnd.push_back({j,addr[k],z.w,z.word});
            if(!dir)j+=z.w;
        }
        assert(i==j&&int(bnd.size())==b.active);
        if(dir)std::reverse(bnd.begin(),bnd.end());
        return bnd;
    }
};
}
