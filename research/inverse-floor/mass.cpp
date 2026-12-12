#define TRACE_MASS
#include "firstwrite.hpp"
using namespace burst;using namespace std;
struct Audit{
    Ink a,q;
    V<u> score,depth,row,visits,lf;
    V<b> book;
    wide tests=0,unseen=0,partial=0,points=0,starts=0,multiple=0;
    u run(const Input&s,bool pin,u blk,ostream*archive){
        a.setup<false>(s,0);
        a.producer.assign(s.n,inf);a.donor.assign(s.n,inf);
        a.write<true>();
        // A completely independent reachability count on dense LF rows.
        visits.assign(a.p.size(),0);row.resize(s.n);lf.resize(s.n);
        array<u,256> f{},base{};
        for(u x:s.r)f[x&255]+=x>>8;
        exclusive_scan(f.begin(),f.end(),base.begin(),0u);
        u cursor=0;
        for(u x:s.r){
            u n=x>>8;auto&y=base[x&255];
            iota(lf.begin()+cursor,lf.begin()+cursor+n,y);cursor+=n;y+=n;
        }
        for(u j=0;j<a.p.size();j++){
            auto t=a.p[j];
            fill_n(row.begin()+t.from,t.w,j);
        }
        u x=s.p,period=0;
        do{visits[row[x]]++;x=lf[x];period++;assert(period<=s.n);}while(x!=s.p);
        assert(s.n-a.end==period);if(pin)assert(period==s.n);
        if(period<s.n)multiple++;
        // Traffic is a sum down the strict point-copy order. This path
        // doesn't read active ids until every beneficiary was counted.
        score.assign(s.n,1);depth.assign(s.n,0);
        for(u i=a.end;i<s.n;i++){
            u j=a.donor[i];if(j==inf)continue;
            assert(j>i&&j<s.n&&a.output[i]==a.output[j]);score[j]+=score[i];depth[j]=max(depth[j],depth[i]+1);
        }
        book.resize(s.n);wide literal=0,weighted=0;
        u maxm=0,maxdepth=0,tight=0;
        for(u i=a.end;i<s.n;i++){
            u z=a.producer[i],width=z==inf?1:a.p[z].w,reach=z==inf?1:visits[z];
            assert(score[i]==reach&&score[i]<=width);
            if(pin)assert(score[i]==width);
            if(width!=reach)partial++;
            if(a.donor[i]==inf){literal++;weighted+=width;}
            tight+=width>1;maxm=max(maxm,score[i]);maxdepth=max(maxdepth,depth[i]);
            book[i]=b(min(255u,width));
        }
        if(pin)assert(weighted==s.n);
        if(archive){
            archive->write(reinterpret_cast<const char*>(&s.n),4);
            archive->write(reinterpret_cast<const char*>(book.data()),s.n);
            assert(*archive);
        }
        for(u j=0;j<visits.size();j++)if(!visits[j])unseen++;
        points+=period;tests++;
        if(!pin)a.finish();
        assert(!memcmp(s.truth.data(),a.output.data(),s.n));
        if(!pin)return 0;
        u checked=0;
        // Recompile the thick-only action independently at five cuts.
        // No raw equality test alone can establish the same displacement.
        for(u h:{1,4,8,16,64}){
            q.setup<false>(s,h);q.producer.assign(s.n,inf);q.donor.assign(s.n,inf);q.write<true>();
            for(auto t:q.p)if(t.a<256&&t.w>h){
                auto z=a.p[row[t.from]];
                assert(t.from==z.from&&t.w==z.w);
                assert(t.to==z.to&&t.len==z.len&&t.len>0);
                assert(!memcmp(q.output.data()+t.start,a.output.data()+z.start,t.len));
                checked++;
            }
            for(auto z:a.p)if(z.a!=256&&z.w>h)starts++;
        }
        cout<<blk<<'\t'<<s.n<<'\t'<<literal<<'\t'<<weighted<<'\t'<<tight<<'\t'<<maxm<<'\t'
            <<maxdepth<<'\t'<<checked<<'\n';
        return checked;
    }
};
void tiny(){
    Audit a;
    for(u z:{2,3})for(u n=1,end=z;n<=(z==2?11:7);n++,end*=z)for(u value=0;value<end;value++){
        Input s;s.n=n;Bytes l(n);
        V<u>psi(n);iota(psi.begin(),psi.end(),0u);
        for(u i=0,x=value;i<n;i++,x/=z){
            l[i]=x%z;
            if(i&&l[i]==l[i-1])s.r.back()+=256;
            else s.r.push_back(256+l[i]);
        }
        stable_sort(psi.begin(),psi.end(),[&](u x,u y){return l[x]<l[y];});
        for(u p=0;p<n;p++){
            s.p=p;s.truth.clear();
            u x=p;
            for(u i=0;i<n;i++){x=psi[x];s.truth.push_back(l[x]);}
            a.run(s,false,0,nullptr);
        }
    }
    cerr<<"tiny nmarks "<<a.tests<<" points "<<a.points<<" partial assignments "<<a.partial<<" missing pieces "<<a.unseen<<" multi "<<a.multiple<<'\n';
}
int main(int argc,char**argv){
    tiny();assert(argc==4);
    ifstream in(argv[1],ios::binary),ref(argv[2],ios::binary);
    ofstream out(argv[3],ios::binary);
    assert(in&&ref&&out);
    Input s;u id=0;Audit a;wide confirmations=0;
    cout<<"block\tn\tliterals\tweighted\tmulti\tpeak\tdepth\tchecked\n";
    while(s.read(in,ref))confirmations+=a.run(s,true,id++,&out);
    assert(a.starts==confirmations);
    cerr<<"pin nmarks "<<a.tests<<" points "<<a.points<<" partial assignments "<<a.partial<<" missing pieces "<<a.unseen<<" threshold checks "<<confirmations<<'\n';
}
