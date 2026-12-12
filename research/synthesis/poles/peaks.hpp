#pragma once
#include "../previous/count.hpp"
namespace peaks{
using namespace previous;
struct Contact{int a=0,b=0;};
struct Census{
    int n,r;
    vector<Contact> m;
    VI F;
    explicit Census(const Search&s):n(s.n),r(s.base.size()),m(r),F(r){
        // Base strips occur in L order. Distribute the same IDs into F order.
        int start[257]={};
        for(auto&v:s.base)++start[v.symbol+1];
        std::partial_sum(start,start+257,start);
        for(int i=0;i<r;i++)F[start[s.base[i].symbol]++]=i;
        int j=0,k=0;
        while(j<r&&k<r){
            int l=s.base[j].begin+s.base[j].delta,f=s.base[F[k]].begin;
            if(l==f){j++;k++;}
            else if(l<f){
                m[F[k-1]].a++;j++;
            }else{
                m[j-1].b++;k++;
            }
        }
        if(j<r)m[F.back()].a+=r-j;
        if(k<r)m.back().b+=r-k;
    }
    void set(Search&s,char c)const{
        for(int i=0;i<r;i++){
            auto&v=s.base[i];int w=v.end-v.begin-1,a=m[i].a,b=m[i].b;
            assert(a>=0&&a<=w&&b>=0&&b<=w);
            if(v.begin==s.p)continue;
            int z=n-v.begin;
            switch(c){
                case 'R':break;
                case 'W':z=n-w;break;
                // Ties on covered strips go to smaller F rank.
                case 'A':z+=(a?1:0)*n;break;
                case 'B':z+=(b?1:0)*n;break;
                case 'C':z+=(a+b?1:0)*n;break;
                case 'D':z+=((a>0)+2*(b>0))*n;break;
                case 'E':z+=(2*(a>0)+(b>0))*n;break;
                case 'F':z+=(w==0||a==w||b==w)*n;break;
                case 'G':z+=(w==0||a==w)*n;break;
                case 'H':z+=(w==0||b==w)*n;break;
                case 'I':z+=((a+b)*128/max(1,w))*n;break;
                case 'J':z+=((a+2*b)*128/max(1,w))*n;break;
                case 'K':z+=((2*a+b)*128/max(1,w))*n;break;
                case 'L':z+=(a*128/max(1,w))*n;break;
                case 'M':z+=(b*128/max(1,w))*n;break;
                case 'N':z+=((a>0)+(b>0))*n;break;
                case 'O':z+=min(a+b,1024)*n;break;
                case 'P':z+=(w-a<=1||w-b<=1)*n;break;
                case 'Q':z+=(w-a<=2||w-b<=2)*n;break;
                case 'V':z+=(a+(b>0)>=w||b+(a>0)>=w)*n;break;
                case 'X':z+=(a+b>=w)*n;break;
                case 'Y':z+=(2*(a+b)>=w)*n;break;
                case 'Z':z+=(4*(a+b)>=w)*n;break;
                default:std::abort();
            }
            v.priority=z;
        }
    }
};
struct Ledger{
    struct Chain{
        VI list,start;
        int one=0;
    };
    Chain rows;
    explicit Ledger(const Gaps&q){
        rows.list.reserve(q.n-q.r);
        for(int j=0;j<q.n;j++)if(q.inner[j]&&!q.arrive[j]){
            rows.start.push_back(rows.list.size());
            int x=j;
            do{rows.list.push_back(q.owner[x]);x=q.link[x];}while(q.inner[x]);
            rows.one+=rows.list.size()==1+size_t(rows.start.back());
        }
        assert(int(rows.list.size())==q.n-q.r);
        rows.start.push_back(rows.list.size());
    }
    struct Price{int fresh=0,call=0,record=0,parent=0,exact=0,badA=0,badB=0;};
    Price price(const Search&s)const{
        Price z;z.fresh=s.base.size();z.call=z.fresh;
        VI stack;Bytes right;
        auto p=[&](int j){return s.base[rows.list[j]].priority;};
        for(int k=1;k<int(rows.start.size());k++){
            int a=rows.start[k-1],b=rows.start[k],h=-1;
            if(b-a>2){
                for(int j=a+1;j<b-1;j++)h=max(h,p(j));
                z.exact+=(p(a)>h&&p(b-1)>=p(a));
                z.badA+=p(a)<=h;z.badB+=p(b-1)<p(a);
            }
            h=-1;right.resize(b-a);
            for(int i=b;i-->a;){
                right[i-a]=p(i)>h;
                z.fresh+=right[i-a];
                h=max(h,p(i));
            }
            stack.clear();
            int cost=0;
            for(int i=a;i<b;i++){
                int h=p(i);
                while(!stack.empty()&&p(stack.back())<=h)stack.pop_back();
                if(stack.empty()){z.record++;cost++;}
                else if(right[stack.back()-a]){z.parent++;cost++;}
                stack.push_back(i);
            }
            if(b-a<3)assert(cost==b-a);
            else{int top=-1;
                for(int j=a+1;j<b-1;j++)top=max(top,p(j));
                assert((cost==2)==(p(a)>top&&p(b-1)>=p(a)));
            }
            z.call+=cost;
        }
        return z;
    }
};
}
