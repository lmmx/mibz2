#pragma once
#include "run.hpp"
namespace levels {
struct Final {
    const Program& p;
    const Book& d;
    vector<Band> v;
    vector<int> queue,index;
    int distinct=0,bands=0,raw=0,longest=0;
    explicit Final(const Links& x):p(x.p),d(x.book),v(x.bands()),index(p.m,-1){
        for(auto& a:p.queue)queue.insert(queue.end(),a.begin(),a.end());
        assert(int(queue.size())==p.m);
        vector<char> seen(d.rules.size());
        int area=0;
        for(int i=0;i<int(v.size());i++){
            auto z=v[i];
            assert(z.l>=0&&z.l+z.w<=p.m&&z.f>=0&&z.f+z.w<=p.m);
            for(int j=0;j<z.w;j++){assert(index[z.l+j]<0);index[z.l+j]=i;}
            int k=d.len(z.word);area+=z.w*k;longest=std::max(longest,k);bands+=k;
            if(!seen[z.word]){seen[z.word]=1;++distinct;raw+=k;}
        }
        assert(area==p.n);
    }
    std::optional<Bytes> emit()const{
        int x=p.root,k=0,last=-1,n=0;Bytes out;
        vector<int> stack;
        for(int j=0;j<p.m;j++){
            if(j&&x==p.root)return {};
            auto z=v.at(index.at(x));
            stack.push_back(z.word);
            while(!stack.empty()){
                int u=stack.back();stack.pop_back();
                if(u>256){
                    auto t=d.rules[u];stack.push_back(t.rest);stack.push_back(t.first);
                }else{
                    assert(u>0);int a=u-1;++n;
                    if(k==4){out.insert(out.end(),a,Byte(last));last=-1;k=0;}
                    else{k=last==a?k+1:1;last=a;out.push_back(a);}
                }
            }
            x=queue.at(z.f+x-z.l);
        }
        if(x!=p.root||n!=p.n||k==4)return {};
        return out;
    }
};
// Dense oracle on the original BWT, no copy of the compile pass.
inline void audit(const Column& c,const Links& t,int h){
    auto& p=t.p;int n=c.n;
    vector<char> start(n),exit(n);
    for(auto e:c.runs)for(int j=0;j<e.len;j++){
        int x=e.source+j,y=e.dest+j;
        int width=e.len;
        if(e.source<=c.primary&&c.primary<e.source+e.len)
            width=x<c.primary?c.primary-e.source:e.source+e.len-c.primary-1;
        if(x==c.primary||e.len<=p.cut||p.level(width)<h)start[x]=exit[y]=1;
    }
    vector<int> map,position(n,-1);
    int m=0;
    for(int i=0;i<n;i++){
        if(start[i])map.push_back(i);
        if(exit[i])position[i]=m++;
    }
    assert(m==int(map.size())&&m==t.m);
    Dense d(c);
    int total=0;
    vector<char> visited(n);
    for(auto z:t.bands()){
        Bytes s;t.book.spell(z.word,s);
        for(int u=0;u<z.w;u++){
            int x=map.at(z.l+u);
            for(int j=0;j<int(s.size());j++){
                assert(!visited[x]);visited[x]=1;
                assert(d.f[x]==s[j]&&exit[x]==(j+1==int(s.size())));
                if(exit[x])assert(z.f+u==position[x]);
                ++total;
                x=d.psi[x];
            }
        }
    }
    assert(total==n);
}
}
