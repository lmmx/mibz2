#define CHOICE_NO_MAIN
#include "choicelevel.cpp"
struct Solver:In{
    V<u> rf,rb;
    struct Price { u changed=0,both=0,excess=0,height=0,miss=0; };
    void prepare_reverse(){
        rf.assign(a.size()+1,0);
        for(auto [x,y]:e)rf[y+1]++;
        std::partial_sum(rf.begin(),rf.end(),rf.begin());
        rb.resize(e.size());
        auto p=rf;
        for(auto [x,y]:e)rb[p[y]++]=x;
    }
    void check(const V<u>&choice,Price&out)const{
        V<Byte> time(a.size(),1);
        V<std::array<u,17>> use(k);
        for(u i:order){
            auto mask=choice[ids[i]];
            auto start=1u<<time[i];u bits=mask&-start;
            assert(bits);time[i]=std::countr_zero(bits);
            out.height=std::max(out.height,u(time[i]));
            use[ids[i]][time[i]]++;
            for(u j=first[i];j<first[i+1];j++){
                auto&z=time[by[j]];
                z=std::max(z,Byte(1+time[i]));
            }
        }
        for(auto [x,y]:e)assert(time[x]<time[y]);
        for(auto&v:use){
            u total=std::accumulate(v.begin(),v.end(),0u);
            u r=*std::max_element(v.begin(),v.end());
            out.both+=r<total;out.changed+=total-r;
        }
    }
    Price fit(u limit,bool rev,u method,V<u>&choice)const{
        V<Byte> floor(a.size(),1);
        choice.assign(k,0);
        auto&start=rev?rf:first;auto&links=rev?rb:by;
        Price result;
        for(u s=0;s<order.size();){
            auto who=[&](u x){return order[rev?order.size()-1-x:x];};
            u c=ids[who(s)],end=s+1;
            while(end<order.size()&&ids[who(end)]==c)end++;
            u lo=limit,hi=1,crit=0,deadline=limit;
            // Aggregate policy weights subject to upper and lower
            // bounds for the remaining uncollapsed copies.
            std::array<u,17> most{};
            std::array<std::uint64_t,17> cost{};
            for(u x=s;x<end;x++){
                u i=who(x),d=floor[i],suffix=rev?a[i].h:tops[i];
                lo=std::min(lo,d);hi=std::max(hi,d);
                u weight=method==3?0:method==4?1:method==5?2:method==6?4:0;
                cost[d]+=std::uint64_t(1)<<(weight*(suffix-1));
                most[d]=std::max(most[d],suffix);
            }
            u h=hi;
            for(u d=lo;d<=hi;d++)if(most[d]){
                u latest=limit+1-most[d];
                if(latest<hi){crit=d;deadline=std::min(deadline,latest);}
            }
            if(deadline<crit){result.miss=1;return result;}
            if(lo<hi){
                u lower=std::max(lo,crit),upper=std::min(hi-1,deadline);
                assert(lower<=upper);
                if(method==0)h=lower;
                else if(method==1)h=upper;
                else if(method==2)h=(lower+upper)/2;
                else{
                    std::uint64_t saving=0,sum=0;
                    h=lower;
                    for(u x=lo;x<=upper;x++){
                        sum+=cost[x];
                        if(x>=lower&&sum*(hi-x)>saving){
                            h=x;saving=sum*(hi-x);
                        }
                    }
                }
            }
            auto bit=[&](u v){return 1u<<(rev?limit+1-v:v);};
            choice[c]=bit(h)|bit(hi);
            for(u x=s;x<end;x++){
                auto i=who(x);u v=floor[i]<=h?h:hi;
                assert(v+(rev?a[i].h:tops[i])<=limit+1);
                for(u j=start[i];j<start[i+1];j++)floor[links[j]]=std::max(floor[links[j]],Byte(1+v));
            }
            s=end;
        }
        check(choice,result);assert(result.height<=limit);
        return result;
    }
    void run(u layout,std::ofstream&dst){
        index();prepare_reverse();V<u> set,best;
        for(u limit=worst;limit<=16;limit++){
            u few=nil;
            for(bool rev:{false,true})for(u scheme=0;scheme<7;scheme++){
                Price p=fit(limit,rev,scheme,set);
                if(!p.miss&&p.changed<few){best=set;few=p.changed;}
                std::cout<<layout<<'\t'<<limit<<'\t'<<rev<<'\t'<<scheme<<'\t'<<p.height<<'\t'<<p.both<<'\t'<<p.changed<<'\n';
            }
            if(few!=nil){
                dst.write((const char*)&layout,4);dst.write((const char*)&limit,4);
                dst.write((const char*)&k,4);dst.write((const char*)best.data(),4*k);assert(dst);
            }
        }
    }
};
int main(int argc,char**argv){
    assert(argc==3);std::ifstream src(argv[1],std::ios::binary);
    std::ofstream saved(argv[2],std::ios::binary);assert(src&&saved);
    Solver g[4],b;
    for(u j=0;j<431;j++)for(u k=0;k<3;k++){
        u i,m;read(src,i);read(src,m);assert(j==i&&k==m);
        vec(src,b.a);vec(src,b.e);g[m].append(b);g[3].append(b);
    }
    assert(src.peek()==-1);
    std::cout<<"mode\tbudget\treverse\tpolicy\theight\tvarying\tchanged\n";
    for(u i=0;i<4;i++)g[i].run(i,saved);
}
