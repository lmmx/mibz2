#pragma once
#include "stack.hpp"
#include <map>
namespace namestack {
struct Range {int l,w,d,t,id,p;}; // t<0 is a shadow, p is a word offset
struct Counts {
    int steps=0,unit=0,roots=0,published=0,joins=0,marks=0,broken=0,lower=0,peak=0;
    int head=0,inner=0,mid=0,read=0,miss=0,tail=0,cap=0,maxd=0,maxchain=0;
    int puts=0,lost=0,claims=0,longest=0,aliases=0,shadow=0,deep=0;
};
struct Grid {
    std::map<int,Range> rows;
    Counts& b;
    explicit Grid(Counts& z):b(z){}
    Range read(int x){
        auto it=rows.upper_bound(x);
        // A port emitted at the depth limit can already have
        // disappeared. In that case no fresh shadow is needed.
        if(it==rows.begin()||std::prev(it)->first+std::prev(it)->second.w<=x){
            ++b.miss;
            int end=it==rows.end()?1000000:it->first;
            return {x,end-x,0,-2,0,-1};
        }
        --it;Range a=it->second;
        assert(a.l<=x&&x<a.l+a.w);
        ++b.read;b.inner+=x!=a.l;
        b.deep+=x!=a.l&&a.t>=0;
        int d=x-a.l;
        if(a.t>=0)a.t+=d;
        a.l=x;a.w-=d;return a;
    }
    void put(Range a){
        auto it=rows.lower_bound(a.l);
        assert(a.w>0&&a.l>=0);
        assert(it==rows.end()||it->first>=a.l+a.w);
        assert(it==rows.begin()||std::prev(it)->second.l+std::prev(it)->second.w<=a.l);
        if(a.t<0){
            if(it!=rows.begin()){
                auto k=std::prev(it);auto q=k->second;
                if(q.t<0&&q.d==a.d&&q.l+q.w==a.l){
                    a.l=q.l;a.w+=q.w;rows.erase(k);++b.aliases;
                }
            }
            if(it!=rows.end()){
                auto q=it->second;
                if(q.t<0&&q.d==a.d&&a.l+a.w==q.l){
                    a.w+=q.w;it=rows.erase(it);++b.aliases;
                }
            }
        }
        rows.emplace_hint(it,a.l,a);++b.puts;b.peak=std::max(b.peak,int(rows.size()));
    }
    void remove(int x,int width){
        auto it=rows.upper_bound(x);
        assert(it!=rows.begin());--it;
        Range q=it->second;
        assert(q.l<=x&&x+width<=q.l+q.w);++b.lost;
        int a=x-q.l,beyond=a+width;
        if(a)it->second.w=a;
        else rows.erase(it);
        if(beyond<q.w){
            if(a)++b.mid;
            q.l=x+width;q.w-=beyond;
            if(q.t>=0)q.t+=beyond;
            put(q);
        }
    }
};
struct Ranges {
    Counts b;
    Grid g;
    Book book;
    vector<Range> path,yield;
    vector<int> index;
    int h,p,n,a=0,i=0;
    explicit Ranges(int k,const ColumnWord&u):g(b),h(k),p(u.p),n(u.n){}
    void event(int c,int f,int w,const vector<int>& cuts){
        while(w){
            while(i>=cuts[a+1])++a;
            int k=std::min(w,cuts[a+1]-i);
            if(p>i)k=std::min(k,p-i);else if(i==p)k=1;
            int d=0;
            if(f<i){
                auto q=g.read(f);assert(q.t==-1);++b.claims;
                k=std::min(k,q.w);d=q.d;
            }
            int t=i;
            path.clear();
            bool flag=false,newslot=false;
            for(;;){
                if(t==f)break;
                if(k>std::abs(f-t)){k=std::abs(f-t);++b.cap;}
                if(t==i&&t>=cursors[a]){
                    // Previously unclaimed slot of the current F bucket.
                    flag=true;newslot=true;break;
                }
                auto q=g.read(t);k=std::min(q.w,k);
                if(q.t==-2)break;
                if(q.t<0){
                    assert(q.d<=d+1);
                    flag=true;break;
                }
                if(q.d>d){++b.lower;break;}
                assert(path.empty()||path.back().d<q.d);
                path.push_back(q);
                t=q.t;
            }
            assert(k>0);
            int word=a+1,mark=p==i?0:-1;
            if(f<i)g.remove(f,k);
            for(auto q:path){
                if(q.p>=0){assert(k==1&&mark<0);mark=book.len(word)+q.p;}
                word=book.pair(word,q.id);
                ++b.joins;g.remove(q.l,k);
            }
            if(flag){
                ++b.marks;
                if(!newslot)g.remove(t,k);
                g.put({t,k,std::min(h,d+1),-1,0,-1});
            }
            Range u{f,k,d,t,word,mark};
            if(d==h||f==t){
                b.roots+=(f==t)*k;b.published+=k;
                yield.push_back(u);index.push_back(i);
            }else g.put(u);
            ++b.steps;b.unit+=k==1;
            b.maxd=std::max(b.maxd,d);b.maxchain=std::max(b.maxchain,int(path.size()));
            i+=k;w-=k;f+=k;cursors[c]=f;
        }
    }
    vector<int> cursors;
    void run(const ColumnWord& u){
        vector<int> x(u.size.size()+1);
        std::partial_sum(u.size.begin(),u.size.end(),x.begin()+1);
        cursors=x;
        for(auto z:u.runs)event(z.a,cursors[z.a],z.w,x);
        assert(i==n&&g.rows.empty());
    }
    // Verify endpoints and every letter separately. No hash involved.
    void check(const ColumnWord& u,const Collect& ref)const{
        auto f=u.labels();auto p=u.psi();
        int j=0;
        for(int y=0;y<int(yield.size());y++){
            auto z=yield[y];Bytes x;book.spell(z.id,x);
            for(int s=0;s<z.w;s++){
                auto q=ref.out.at(j++);
                assert(q.row==index[y]+s&&q.enter==z.l+s&&q.leave==z.t+s&&q.len==int(x.size())&&q.mark==z.p);
                int e=q.row;
                for(auto c:x){assert(f[e]==c);e=p[e];}
            }
        }
        assert(j==int(ref.out.size()));
    }
    // Full collapse. The expression is rooted at the highest physical
    // rank, so rotate at the inherited mark before scalar delivery.
    std::optional<Bytes> emit(const ColumnWord& u)const{
        if(b.published!=1||yield.size()!=1||yield.front().p<0)return {};
        auto z=yield.front();Bytes x;
        book.spell(z.id,x);
        if(int(x.size())!=n||z.l!=z.t)return {};
        std::rotate(x.begin(),x.begin()+z.p,x.end());
        Bytes out;int k=0,last=-1;
        for(int a:x){
            int c=u.value[a]-1;
            if(k==4){out.insert(out.end(),c,Byte(last));last=-1;k=0;}
            else{k=last==c?k+1:1;last=c;out.push_back(c);}
        }
        if(k==4)return {};
        return out;
    }
};
}
