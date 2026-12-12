#include "late.hpp"
namespace late{
template<class T>
void price(u i,const char*label,const V<T>&v,const V<T>&w){
    u a=v.size()*sizeof(T),c=w.size()*sizeof(T),n=std::min(a,c);
    const b*x=(const b*)v.data(),*y=(const b*)w.data();
    u changes=0,words=0,lines=0,fixed=0,stores=0,lo=0,first=n,last=n;
    for(u j=0;j<n;j++)if(x[j]!=y[j]){
        changes++;first=std::min(first,j);
        if(j/sizeof(T)!=last/sizeof(T)||last==n)words++;
        if(j/64!=last/64||last==n)lines++;
        if(j/32!=last/32||last==n)fixed++;
        if(j>=lo){stores++;lo=j+32;}
        last=j;
    }
    assert(stores<=fixed&&stores*32>=changes&&fixed<=lines*2);
    std::cout<<i<<'\t'<<label;
    for(u v:{a,c,n,changes,words,lines,fixed,stores,first})std::cout<<'\t'<<v;
    std::cout<<'\n';
}
}
int main(int argc,char**argv){
    using namespace late;assert(argc==5);
    std::ifstream f(argv[2],std::ios::binary),u1(argv[3],std::ios::binary),u2(argv[4],std::ios::binary);
    assert(f&&u1&&u2);Bytes alt((std::istreambuf_iterator<char>(f)),{});
    Frozen a,c;Bytes old,fresh;Collector d;
    std::cout<<"i\tkey\ta\tb\tcommon\tbytes\tentries\tlines\tfixed\tstores\tfirst\n";
    each(argv[1],[&](u i,const Block&z,const Lap&l,const Bytes&){
        a.read(u1,old);c.read(u2,fresh);
        payload::Cursor b{alt,z.start};assert(b.marker());Block other;other.parse(b);
        assert(other.crc==z.crc&&other.beg==z.beg&&other.end==z.end);
        Lap altlap;altlap.trace(other);
        assert(l.decoded==old&&altlap.decoded==fresh);
        compare(z,l,a,d);u names=d.names,uses=d.uses,distinct=d.distinct,lits=d.litbytes;
        compare(other,altlap,c,d);
        assert(names==d.names&&uses==d.uses&&distinct==d.distinct&&lits==d.litbytes);
        assert(a.n==c.n&&a.pool.size()==c.pool.size()&&old.size()==fresh.size()&&a.marks.size()==c.marks.size());
        price(i,"pool",a.pool,c.pool);price(i,"ops",a.ops,c.ops);
        price(i,"marks",a.marks,c.marks);price(i,"output",old,fresh);
    });
    assert(u1.peek()==EOF&&u2.peek()==EOF);
}
