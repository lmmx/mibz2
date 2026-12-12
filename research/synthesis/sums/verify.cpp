#include "sum.hpp"
using namespace sums;
void check(){
    L n=0;
    for(U x=0;x<slots;x++)for(U w=0;w<C;w++){
        U q=bind_one(x,w);assert(expand(q)==x&&word(q)==w);++n;
    }
    U r[48];
    for(U x:{0u,1u,2u,mid-13,mid-1,mid,mid+3,slots-41}){
        for(U w:{0u,1u,127u,C-2,C-1})for(U j=1;j<=40;j++){
            range(r,x,w,j);for(U i=0;i<j;i++)assert(r[i]==bind_one(x+i,w));
        }
    }
    for(U i=0;i<slots;i++)row[i]=bind_one(i,(i*19+7)%C);
    // Exercise every hardware target, including all four ends
    // of the two different representation ranges.
    {
        GS g(row);
        for(U x=0;x<slots;x++){
            Add<false> a(x,row);Add<true>b(x,row);
            for(int i=0;i<2;i++)assert(a.step()==(x*19+7)%C&&b.step()==(x*19+7)%C);
        }
    }
    std::cout<<"exhaustive "<<slots<<' '<<C<<' '<<n<<'\n';
}
template<class Walk>void test(const Data&d,const U*a,Walk w){
    int x=d.mark;
    for(int j=0;j<d.m;j++){
        U v=a[x];assert((v>>D)==w.step());x=v&MASK;
    }
    assert(x==d.mark);
}
void bytes(const Data&d,const U*a,const Bytes&f,U key){
    int x=d.mark;Bytes out,v;
    for(int i=0;i<d.m;++i){
        U q=a[x];auto&b=d.dict.at(q>>D);x=q&MASK;
        out.insert(out.end(),b.rbegin(),b.rend());
    }
    assert(x==d.mark&&int(out.size())==d.n);
    int k=0,h=-1;
    for(auto it=out.rbegin();it!=out.rend();++it){
        int a=*it;
        if(k==4){v.insert(v.end(),a,h);k=0;h=-1;}
        else{v.push_back(a);k=a==h?k+1:1;h=a;}
    }
    assert(k!=4&&v.size()+4==f.size()&&std::equal(v.begin(),v.end(),f.begin()+4));
    assert(crc(v)==key);
}
int main(int argc,char**argv){
    check();if(argc==1)return 0;
    assert(argc==3);
    Work w;V x(MASK+1);
    int blocks=0,admit=0;L m=0,n=0,keep=0,upper=0,final=0;
    GS g(x.data());
    for(int i=0;i<431;i++){
        U k=key(argv[1],i);
        if(!std::filesystem::exists(argv[2]+std::string("/")+std::to_string(k)+".bands"))continue;
        auto d=Data::load(argv[2],k);w.resize(d.m);w.single(d);auto orig=w.A.data();
        construct<0>(d,w.K.data(),row);assert(std::equal(row,row+d.m,orig));
        test(d,orig,Fixed{size_t(d.mark)});
        if(covered(d)){
            construct<1>(d,w.K.data(),row);
            construct<2>(d,w.K.data(),x.data());
            for(int j=0;j<d.m;++j){
                U q=x[j];assert(q==row[j]&&expand(q)==(orig[j]&MASK)&&word(q)==orig[j]>>D);
            }
            test(d,orig,Add<false>(d.mark,row));test(d,orig,Add<true>(d.mark,x.data()));
            ++admit;keep+=d.m;upper+=std::max<int>(0,d.m-mid);
        }
        auto f=file(stem(argv[1],i)+".block");bytes(d,orig,f,k);++blocks;m+=d.m;n+=d.n;final+=f.size()-4;
    }
    assert(blocks==233);
    std::cout<<"actual "<<blocks<<' '<<m<<' '<<n<<' '<<final<<" eligible "<<admit<<' '<<keep<<" upper "<<upper<<'\n';
}
