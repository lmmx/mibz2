#pragma once
#include "lift.hpp"
namespace dilate {
struct Section {
    vector<Wire> w;
    vector<int> queue;
    vector<Byte> terminal;
    int root=-1;
    Section(const suffix::ColumnWord& u,const vector<char>& mask){
        int x=0,d=u.size.size(),n=0;
        vector<int> start(d+1);std::partial_sum(u.size.begin(),u.size.end(),start.begin()+1);
        vector<vector<int>> q(d);
        for(int i=0;i<int(u.runs.size());i++){
            auto a=u.runs[i];int b=u.value[a.a]-1;
            auto& f=start[a.a];
            auto cut=[&](int k){
                if(x<=u.p&&u.p<x+k)root=n+u.p-x;
                for(int j=0;j<k;j++)q[a.a].push_back(n++);
                x+=k;f+=k;
            };
            auto keep=[&](int k){
                if(k)w.push_back({x,f,k,b});
                x+=k;f+=k;
            };
            if(!mask[i])cut(a.w);
            else if(x<=u.p&&u.p<x+a.w){
                int last=x+a.w;keep(u.p-x);cut(1);keep(last-x);
            }else keep(a.w);
        }
        for(int i=0;i<d;i++){
            terminal.insert(terminal.end(),q[i].size(),Byte(u.value[i]-1));
            queue.insert(queue.end(),q[i].begin(),q[i].end());
        }
        assert(root>=0&&root<n&&x==u.n);
    }
};
struct Product {int source,dest,w,id,skip;};
struct Reader {
    const Section& s;
    Spine spine;
    vector<Product> job;
    vector<int> lookup;
    bool valid=false;
    int clips=0,bands=0;
    explicit Reader(const Section& sec,const Lift& a):s(sec){
        if(!spine.build(a.g))return;
        lookup.assign(a.m,-1);
        int i=0,pos=0,area=0,tail=0;
        // Walk the output in order of exits. The start reference is
        // a coordinate among augmented starts. Invert it on demand.
        vector<int> boundaries;
        for(auto t:a.slots){boundaries.push_back(pos);pos+=t.w;}
        assert(pos==a.m);
        int v=spine.head;
        while(v>=0){
            auto h=spine.nodes[v];++bands;
            int k=h.w,x=h.prev[1];
            int j=int(std::upper_bound(boundaries.begin(),boundaries.end(),x)-boundaries.begin())-1;
            while(k){
                auto t=a.slots.at(j);int d=x-boundaries[j];
                int w=std::min(k,t.w-d),src=t.base+d;
                assert(w>0&&t.skip<=spine.rules[h.id].len);
                int z=job.size();
                job.push_back({src,i,w,h.id,t.skip});
                for(int b=0;b<w;b++){assert(lookup[src+b]<0);lookup[src+b]=z;}
                int len=spine.rules[h.id].len-t.skip;
                assert(len>=0&&int64_t(area)+int64_t(w)*(len+1)<=a.n);
                area+=(len+1)*w;
                x+=w;i+=w;k-=w;++j;
            }
            v=h.next[0];++tail;
        }
        clips=job.size()-tail;valid=i==a.m&&area==a.n;
    }
    // Explicit consumer, omitting entire prefix subtrees where possible.
    template<class Yield> void spell(int id,int skip,vector<int>& path,Yield put)const{
        if(id)path.push_back(id);
        while(!path.empty()){
            int t=path.back();path.pop_back();
            auto v=spine.rules[t];
            if(skip>=v.len){skip-=v.len;continue;}
            if(t<257)put(t-1);
            else{path.push_back(v.r);path.push_back(v.l);}
        }
        assert(skip==0);
    }
    std::optional<Bytes> emit(int n)const{
        if(!valid)return {};
        int r=s.root,total=0,last=-1,k=0;
        Bytes b;vector<int> path;
        auto add=[&](int c){
            ++total;
            if(k==4){b.insert(b.end(),c,Byte(last));k=0;last=-1;}
            else{k=last==c?k+1:1;b.push_back(c);last=c;}
        };
        for(int j=0;j<int(s.queue.size());j++){
            if(j&&r==s.root)return {};
            auto x=job.at(lookup.at(r));
            spell(x.id,x.skip,path,add);
            int f=x.dest+r-x.source;
            add(s.terminal[f]);r=s.queue[f];
        }
        if(r!=s.root||total!=n||k==4)return {};
        return b;
    }
    // Compare every ordered word and link, including branches outside
    // the marked component, on small inputs.
    void audit(const Column& c)const{
        if(!valid)return;
        Dense d(c);
        vector<int> key(c.n,-1),map;
        for(auto t:s.w)for(int j=0;j<t.w;j++)key[t.l+j]=-2;
        for(int j=0;j<c.n;j++)if(key[j]==-1){key[j]=map.size();map.push_back(j);}
        assert(map.size()==lookup.size()&&map[s.root]==c.primary);
        vector<int> q;
        for(auto h:job){
            Bytes b;spell(h.id,h.skip,q,[&](int a){b.push_back(a);});
            for(int l=0;l<h.w;l++){
                int x=map[h.source+l];
                for(int a:b){assert(d.f[x]==a);x=d.psi[x];assert(key[x]==-2);}
                assert(d.f[x]==s.terminal[h.dest+l]);
                x=d.psi[x];assert(key[x]==s.queue[h.dest+l]);
            }
        }
    }
};
}
