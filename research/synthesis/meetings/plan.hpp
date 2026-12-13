#pragma once
#include "cause.hpp"
namespace meetings {
using Work=V<BlockPlan>;
using At=V<Clock>;
struct Place{u i,t;};
struct One{
    At tag;u height=0;
    explicit One(const BlockPlan&b,bool parallel){
        Clock prev{};
        tag.resize(b.dates.size());
        for(u t=1;t<b.dates.size();t++){
            auto&v=b.dates[t];u peak=1;
            for(u j=0;j<K;j++){
                if(!v.load[j])continue;
                u h=std::max(1u,prev[j]);
                for(u r=0;r<K;r++)if(u a=v.due.past[j][r]){
                    assert(tag[a][r]);h=std::max(h,1+tag[a][r]);
                }
                tag[t][j]=h;peak=std::max(peak,h);prev[j]=h;
            }
            if(!parallel){
                peak=std::max(peak,height);
                for(u j=0;j<K;j++)if(v.load[j])tag[t][j]=prev[j]=peak;
            }
            if(v.active())height=std::max(height,peak);
        }
    }
};
struct Plan{
    const Work&b;
    V<At> at;
    V<u> admit,finish,want;
    V<Place> sequence;
    u count=0;
    explicit Plan(const Work&x):b(x),at(x.size()),admit(x.size()),finish(x.size()),want(x.size()){
        for(u i=0;i<b.size();i++)at[i].resize(b[i].dates.size());
    }
    // For each successive group use exactly D's event order.
    void grouped(u k,char choice){
        for(u i=0;i<b.size();i+=k){
            u end=std::min(u(b.size()),i+k),limit=0;
            for(u j=i;j<end;j++){
                admit[j]=count;limit=std::max(limit,u(b[j].dates.size()));
            }
            for(u t=1;t<limit;t++){
                bool seen=false;
                for(u j=i;j<end;j++)if(t<b[j].dates.size()&&b[j].dates[t].active()){
                    sequence.push_back({j,t});
                    auto&z=b[j].dates[t];
                    u due=1;
                    for(u w=0;w<K;w++){
                        for(u a=0;a<K;a++)if(u h=z.due.past[w][a]){
                            assert(at[j][h][a]);
                            due=std::max(due,at[j][h][a]+1);
                        }
                    }
                    u h=0;
                    if(choice=='Q'||(choice=='F'&&!seen))h=1;
                    if(choice=='G')h=count<due;
                    assert(choice=='Q'||choice=='G'||choice=='F');
                    count+=h;assert(count>=due);seen=true;
                    for(u w=0;w<K;w++)if(z.load[w])at[j][t][w]=count;
                }
            }
        }
        if(choice=='G'){
            // The first event of a new group may share its predecessor's phase.
            // All blocks supplied as in D. Account this earlier admission too.
            for(u i=0;i<b.size();i+=k){
                u low=inf;
                for(u j=i;j<std::min(u(b.size()),i+k);j++)for(auto&v:at[j])
                    for(u t:v)if(t)low=std::min(low,t);
                if(low!=inf)for(u j=i;j<std::min(u(b.size()),i+k);j++)admit[j]=low-1;
            }
        }
        settle();
    }
    void lanes(u k){
        Clock last{};
        for(u i=0;i<b.size();i+=k){
            u end=std::min(u(b.size()),i+k),limit=0;
            for(u j=i;j<end;j++)limit=std::max(limit,u(b[j].dates.size()));
            u low=inf;
            for(u t=1;t<limit;t++)for(u j=i;j<end;j++)if(t<b[j].dates.size()&&b[j].dates[t].active()){
                auto&z=b[j].dates[t];sequence.push_back({j,t});
                for(u w=0;w<K;w++)if(z.load[w]){
                    u h=std::max(1u,last[w]);
                    for(u a=0;a<K;a++)if(u r=z.due.past[w][a]){
                        assert(at[j][r][a]);
                        h=std::max(h,at[j][r][a]+1);
                    }
                    last[w]=at[j][t][w]=h;
                    count=std::max(count,h);low=std::min(low,h);
                }
            }
            for(u j=i;j<end;j++)admit[j]=low==inf?count:low-1;
        }
        settle();
    }
    // Ordered release with at most k admitted blocks and at most cap bytes.
    void rolling(u k,u cap,bool split,bool protect=false,bool cheap=false){
        u head=0;uint64_t hot=0;u hold=0;
        for(u i=0;i<b.size();i++){
            auto&g=b[i];One z(g,split);
            if(cheap){
                z.height=0;
                for(u t=1;t<g.dates.size();t++)if(g.dates[t].active()){
                    z.height++;
                    for(u j=0;j<K;j++)if(g.dates[t].load[j])z.tag[t][j]=z.height;
                }
            }
            assert(g.size<=cap);
            hot+=g.size;
            while(i>=head+k||hot>cap){hot-=b[head].size;head++;}
            u start=std::max(hold,head?want[head-1]:0u);
            admit[i]=start;
            for(u t=1;t<g.dates.size();t++)if(g.dates[t].active()){
                sequence.push_back({i,t});
                for(u j=0;j<K;j++)if(z.tag[t][j])at[i][t][j]=start+z.tag[t][j];
            }
            count=want[i]=std::max(count,start+z.height);
            if(protect&&!hold)hold=count;
        }
        settle();
        assert(finish==want);
    }
    void settle(){
        u end=0;
        for(u i=0;i<b.size();i++){
            for(auto&v:at[i])for(u h:v)if(h){assert(h>admit[i]);end=std::max(end,h);}
            finish[i]=end;
        }
        assert(end==count);
    }
    void check(bool commonOrder)const{
        Clock last{};u visited=0,total=0;
        for(auto&v:b)for(auto&t:v.dates)total+=t.active();
        for(auto e:sequence){
            auto&z=b[e.i].dates[e.t];++visited;
            for(u j=0;j<K;j++){
                u d=at[e.i][e.t][j];
                if(!z.load[j]){assert(!d);continue;}
                assert(d>0&&d<=count);
                if(commonOrder){assert(d>=last[j]);last[j]=d;}
                for(u q=0;q<K;q++)if(u h=z.due.past[j][q])
                    assert(d>at[e.i][h][q]);
            }
        }
        assert(total==visited);
        for(auto&g:at){
            Clock prev{};
            for(auto&v:g)for(u j=0;j<K;j++)if(v[j]){assert(prev[j]<=v[j]);prev[j]=v[j];}
        }
    }
    void print(char test,u size,u cap)const{
        V<Clock> service(count+1);
        V<int64_t> bytes(count+2),open(count+2);
        int first=-1;
        for(u i=0;i<b.size();i++){
            auto&g=b[i];
            if(finish[i]>admit[i]){
                bytes[admit[i]+1]+=g.size;bytes[finish[i]+1]-=g.size;
                open[admit[i]+1]++;open[finish[i]+1]--;
            }
            for(u t=1;t<g.dates.size();t++)for(u j=0;j<K;j++)if(u a=at[i][t][j]){
                if(first==-1)first=i;
                service[a][j]+=g.dates[t].load[j];
            }
        }
        V<uint64_t> life(count+1);
        for(u i=1;i<=count;i++){
            auto&l=service[i];
            life[i]=life[i-1]+*std::max_element(l.begin(),l.end());
            open[i]+=open[i-1];bytes[i]+=bytes[i-1];
        }
        uint64_t t=0,c=0,area=0;
        for(u j=0;j<b.size();j++){
            t+=b[j].size*life[finish[j]];c+=b[j].size;area+=uint64_t(b[j].size)*finish[j];
        }
        std::cout<<test<<','<<size<<','<<cap<<','<<count<<','<<life.back()<<','
          <<double(area)/c<<','<<double(t)/c<<','<<finish[first]<<','<<life[finish[first]]<<','
          <<*std::max_element(bytes.begin(),bytes.end())<<','<<*std::max_element(open.begin(),open.end())<<'\n';
    }
};
}
