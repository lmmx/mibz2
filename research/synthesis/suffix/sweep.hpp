#pragma once
#include "../sew/scan.hpp"
namespace suffix {
using namespace sew;
struct Run {int a,w;};
struct Rule {int first,rest,len;};
struct Book {
    vector<Rule> rules;
    Book(){rules.push_back({0,0,0});for(int i=0;i<256;i++)rules.push_back({i,-1,1});}
    int pair(int a,int b){
        if(!b)return a;
        rules.push_back({a,b,rules.at(a).len+rules.at(b).len});
        return int(rules.size())-1;
    }
    int len(int w)const{return rules[w].len;}
    void spell(int w,Bytes& z)const{
        vector<int> stack;
        stack.push_back(w);
        while(!stack.empty()){
            int i=stack.back();stack.pop_back();
            if(i<=256){assert(i>0);z.push_back(i-1);continue;}
            auto v=rules[i];stack.push_back(v.rest);stack.push_back(v.first);
        }
    }
};
struct ColumnWord {
    int n=0,p=-1,offset=0;
    vector<int> value,size;
    vector<Run> runs;
    void add(int a,int k){
        if(!runs.empty()&&runs.back().a==a)runs.back().w+=k;
        else runs.push_back({a,k});
        n+=k;
    }
    static ColumnWord source(const Tape& t){
        ColumnWord u;
        Raw r(t);
        u.p=t.p;u.size.resize(t.alphabet.size());
        for(int a:t.alphabet)u.value.push_back(1+a);
        vector<int> abc(t.alphabet.size());std::iota(abc.begin(),abc.end(),0);
        for(int i=0;i<int(r.rank.size());i++){
            int x=r.rank[i],a=abc[x];
            std::memmove(abc.data()+1,abc.data(),x*sizeof(int));abc[0]=a;
            u.add(a,r.width[i]);u.size[a]+=r.width[i];
        }
        return u;
    }
    void mirror(){
        int d=value.size();
        std::reverse(value.begin(),value.end());std::reverse(size.begin(),size.end());
        std::reverse(runs.begin(),runs.end());for(auto& r:runs)r.a=d-1-r.a;
        p=n-1-p;
    }
    int asc()const{
        vector<int> x(size.size()+1);
        std::partial_sum(size.begin(),size.end(),x.begin()+1);
        int i=0,a=0;
        for(auto t:runs){
            int& f=x[t.a];
            if(f<i)a+=t.w;
            i+=t.w;f+=t.w;
        }
        return a;
    }
    vector<int> labels()const{
        vector<int> f;f.reserve(n);
        for(int j=0;j<int(size.size());j++)f.insert(f.end(),size[j],j);
        return f;
    }
    vector<int> psi()const{
        vector<int> x(size.size()+1),p(n);
        std::partial_sum(size.begin(),size.end(),x.begin()+1);
        int i=0;
        for(auto t:runs)for(int k=0;k<t.w;k++)p[x[t.a]++]=i++;
        assert(i==n);return p;
    }
    // Independent verification of one derivation. Visit each original
    // row exactly once per level, including every tied component.
    void audit(const ColumnWord& v,const Book& book)const{
        auto f=labels(),a=psi(),b=v.psi(),g=v.labels();
        vector<int> p(n,-1);int j=0;
        for(int i=0;i<n;i++)if(a[i]>=i)p[a[i]]=0;
        for(int i=0;i<n;i++)if(p[i]==0)p[i]=j++;
        assert(j==v.n&&p.size()==size_t(n));
        int pages=0,marks=0;
        for(int i=0;i<n;i++)if(p[i]>=0){
            int y=i,d=v.value[g[p[i]]],off=0;
            for(;;){
                if(y==this->p){assert(v.p==p[i]&&v.offset==off+offset);++marks;}
                int k=value[f[y]];off+=book.len(k);++pages;
                if(a[y]>=y){assert(k==d);break;}
                assert(d>256&&book.rules[d].first==k);d=book.rules[d].rest;y=a[y];
            }
            assert(p[a[y]]==b[p[i]]);
        }
        assert(pages==n&&marks==1);
    }
};
struct Cost {
    int step=0,forward=0,publish=0,terminal=0,queued=0,peak=0,pcs=0,heads=0;
    int distinct=0,transposed=0,reads=0,created=0,largest=0,fixed=0;
};
// An already known suffix is identified by its *increasing* name.
// t is the first terminal number, w the number of consecutive copies.
struct Part {int id,t,w;};
struct Waiting {vector<Part> q;int head=0;};
struct Writer {int cursor=-1;};
struct Scatter {int length,word;};
struct Level {
    const ColumnWord& u;
    Book& book;
    ColumnWord v;
    Cost b;
    vector<int> rules;
    vector<Run> arrivals;
    vector<Scatter> map;
    vector<Waiting> wait;
    vector<int> f,cuts,first;
    int terminal=0,remember=-1,suffixlen=0,lastid=-1;
    int previous=-2,current=-1;
    int live=0,high=0,i=0,a=0;
    explicit Level(const ColumnWord& x,Book& d):u(x),book(d),wait(x.value.size()),cuts(x.value.size()+1),first(x.value.size(),-1){
        std::partial_sum(x.size.begin(),x.size.end(),cuts.begin()+1);
        f=cuts;
    }
    // One packet of consecutive, equal, terminal-ordered words arrives
    // at retained rows. Store one template at the head of each target
    // interval. This first version reserves one *slot* per terminal.
    void publish(int id,int t,int w,int incoming){
        if(id!=lastid){
            assert(id>lastid);lastid=id;
            v.value.push_back(rules[id]);v.size.push_back(0);
        }
        v.size.back()+=w;
        int now=v.value.size()-1;
        map[t]={w,now};++b.publish;
        if(t<=remember&&remember<t+w){
            v.p=v.n+remember-t;v.offset=u.offset+book.len(rules[id])-suffixlen;
        }
        if(!arrivals.empty()&&arrivals.back().a==incoming)arrivals.back().w+=w;
        else arrivals.push_back({incoming,w});
        v.n+=w;
    }
    void event(int c,int left){
        int& x=f[c];
        while(left){
            while(i>=cuts[a+1]){++a;previous=-2;}
            Waiting& q=wait[a];bool has=q.head<int(q.q.size());
            bool down=x>i;
            int k=std::min(cuts[a+1]-i,left);
            int tail=-1,t=terminal;
            if(has){
                auto& s=q.q[q.head];k=std::min(s.w,k);
                tail=s.id;t=s.t;s.t+=k;s.w-=k;
                if(!s.w){++q.head;--live;}
            }else{
                // All later slots of this letter terminate too.
                if(first[a]<0)first[a]=terminal;
                terminal+=k;
                map.resize(terminal);
                b.terminal+=k;
            }
            if(previous!=tail){
                assert(previous==-2||tail==-1||(previous>=0&&previous<tail));
                previous=tail;current=rules.size();
                rules.push_back(book.pair(u.value[a],tail<0?0:rules[tail]));
                b.largest=std::max(b.largest,book.len(rules.back()));++b.distinct;
                b.created+=tail>=0;
            }
            if(i<=u.p&&u.p<i+k){remember=t+u.p-i;suffixlen=book.len(rules.back());}
            ++b.step;
            if(down){
                auto& w=wait[c];++b.forward;
                if(w.head<int(w.q.size())&&w.q.back().id==current&&w.q.back().t+w.q.back().w==t)w.q.back().w+=k;
                else{w.q.push_back({current,t,k});++live;++b.queued;b.peak=std::max(b.peak,live);}
            }else{
                b.fixed+=(x==i)*k;
                publish(current,t,k,c);
            }
            i+=k;x+=k;left-=k;
        }
    }
    void run(){
        for(auto t:u.runs)event(t.a,t.w);
        assert(!live&&v.n==terminal&&v.p>=0);
        int m=v.n;v.n=0;
        b.heads=arrivals.size();
        // Zip terminal-order bands with the ordered incoming cut list.
        auto cur=first;
        vector<Scatter> job(cur.size());
        for(auto t:arrivals){
            int& x=cur[t.a];int w=t.w;
            auto& z=job[t.a];
            while(w){
                if(!z.length){z=map.at(x);++b.reads;assert(z.length>0);}
                int k=std::min(w,z.length);
                v.add(z.word,k);
                w-=k;z.length-=k;x+=k;++b.transposed;
            }
        }
        assert(v.n==m&&b.reads==b.publish);
    }
};
}
