#pragma once
#include "../bank/circle.hpp"
#include <deque>
namespace tapes {
using namespace bank;
using T=long long;
// Flat storage positions measured in state names here. A query
// at i with any length through D[i] starts at loc[i].
struct Position {int id=-1;T off=0;};
struct Segment {
    int first;
    T length;
    bool ring=false;
};
struct Assembly {
    int id;
    T head;
    // If cycle>=0 then copy a periodic suffix beginning at cell
    // source.off in that cycle, else use an earlier sealed slice
    // in reverse sealing order. An empty suffix has neither.
    Position source;
    int cycle=-1;
};
struct Result {
    vector<Position> loc;
    vector<Segment> tape;
    vector<Assembly> seal;
    vector<Word> cycles;
    T private_sites=0,extra=0,volume=0;
    int copied=0;
    explicit Result(int n):loc(n){}
    // Expand *only the private segment prefixes*. All remaining
    // positions are filled by bulk copy from a known earlier span
    // or repeated copies of one component's cycle buffer.
    Store emit(const vector<int>& f,const vector<T>& need)const{
        Store z;
        z.tape.resize(tape.size());
        for(int k=int(seal.size())-1;k>=0;k--){
            auto a=seal[k];auto s=tape[a.id];
            auto& v=z.tape[a.id];assert(v.empty());
            v.resize(s.length);int x=s.first;
            for(int i=0;i<a.head;i++){assert(x>=0);v[i]=x;x=f[x];}
            if(a.cycle>=0){
                auto& u=cycles[a.cycle];T i=a.head,j=a.source.off;
                assert(x==u[j]);
                while(i<s.length){
                    int d=std::min<T>(s.length-i,T(u.size())-j);
                    std::copy_n(u.begin()+j,d,v.begin()+i);i+=d;j=0;
                }
            }else if(a.head<s.length){
                auto b=a.source;
                auto& u=z.tape[b.id];
                assert(b.off+s.length-a.head<=T(u.size())&&x==u[b.off]);
                std::copy_n(u.begin()+b.off,s.length-a.head,v.begin()+a.head);
            }
        }
        for(int i=0;i<int(f.size());i++){
            auto t=loc[i];
            if(need[i]){
                assert(t.id>=0);
                assert(t.off+need[i]<=tape[t.id].length||tape[t.id].ring);
            }
            z.map.push_back({t.id,int(t.off),int(need[i])});
        }
        return z;
    }
};
struct Plan:Result{
    const Word& f;const vector<T>& d;
    vector<int> count;
    vector<Position> in;
    int reset=0,whole=0;
    T left(Position a)const{return a.id<0?0:tape[a.id].length-a.off;}
    void end(Position a,Position b){
        T n=left(a);assert(0<=n&&n<=left(b));
        private_sites+=a.off;extra+=n;copied+=n!=0;
        seal.push_back({a.id,a.off,b,-1});
    }
    Position start(int i,T n,bool ring=false){
        int v=tape.size();assert(n>0);
        tape.push_back({i,n,ring});
        return {v,0};
    }
    Position serve(int i,Position active){
        if(d[i]>left(active)){
            if(active.id<0)active=start(i,d[i]);
            else tape[active.id].length=active.off+d[i];
        }
        if(d[i])loc[i]=active;
        if(active.id>=0)++active.off;
        return active;
    }
    // Keep only a best active path per state. A winning record
    // can itself lose at this same state to another child.
    void push(int t,Position a){
        if(a.id<0)return;
        if(!left(a)){end(a,{});return;}
        assert(t>=0);
        auto& b=in[t];
        if(b.id<0){b=a;return;}
        if(left(a)>left(b))std::swap(a,b);
        end(a,b);
    }
    void cycle(int first){
        Word c;
        int s=first;
        do{c.push_back(s);count[s]=0;s=f[s];}while(s!=first);
        int k=c.size(),cut=-1;
        T rem=0;
        for(int i:c)rem=std::max<T>(0,std::max({rem,left(in[i]),d[i]})-1);
        for(int j=0;j<k;j++){
            int i=c[j];
            if(left(in[i])>=rem){cut=j;break;}
            rem=std::max(d[i],rem)-1;
        }
        if(cut<0){
            ++whole;
            auto a=start(first,k,true);
            private_sites+=k;
            for(int j=0;j<k;j++)if(d[c[j]])loc[c[j]]={a.id,j};
            seal.push_back({a.id,k,{},-1});
        }else{
            ++reset;
            Position active;
            for(int j=0;j<k;j++){
                int i=c[(cut+j)%k];auto a=in[i];
                if(left(a)>=left(active))active=a;
                if(d[i]>left(active)&&active.id<0){
                    active=start(i,d[i]);in[i]=active;
                }
                active=serve(i,active);
                if(!left(active))active={};
            }
        }
        // The cyclic suffixes of incoming segments need no path
        // references among themselves. Spell one period once.
        int id=cycles.size();
        for(int j=0;j<k;j++){
            auto a=in[c[j]];
            if(a.id>=0){
                assert(left(a)>0);
                private_sites+=a.off;extra+=left(a);++copied;
                seal.push_back({a.id,a.off,{-1,j},id});
            }
        }
        cycles.emplace_back(std::move(c));
    }
    Plan(const Word& next,const vector<T>& demand):Result(next.size()),f(next),d(demand),count(f.size()),in(f.size()){
        assert(d.size()==f.size());
        for(int j:f)if(j>=0)++count[j];
        Word q;
        int n=f.size();for(int i=0;i<n;i++)if(!count[i])q.push_back(i);
        for(int r=0;r<int(q.size());r++){
            int x=q[r],j=f[x];
            push(j,serve(x,in[x]));
            if(j>=0&&!--count[j])q.push_back(j);
        }
        for(int i=0;i<n;i++)if(count[i])cycle(i);
        for(auto& x:tape)volume+=x.length;
        assert(seal.size()==tape.size()&&volume==private_sites+extra&&private_sites<=T(f.size()));
    }
};
}
