#include "force.hpp"
#include <fstream>
using namespace exposed;
using std::cout;
// Write the compressed weighted coverage problem, one file per block.
// Each path is its ordered list of local vertex numbers and its tariff.
struct Writer {
    const Reduction& h;
    const Model& m;
    vector<int> id,stack;
    std::ofstream f;
    Price amount=0,count=0,nnz=0;
    int length=0;
    Writer(const Reduction& a,const std::string& file):h(a),m(h.m),id(m.size(),-1),f(file){assert(f);}
    void append(int i,Price multiplicity) {
        stack.push_back(id[i]);
        Price charge=multiplicity*h.right.extra[i]*m.fee.step;
        if(charge){
            ++count;amount+=charge;nnz+=stack.size();
            length=std::max(length,int(stack.size()));
            f<<charge;
            for(int j:stack)f<<" "<<j;
            f<<"\n";
        }
        auto& row=h.next[i];
        for(int k=0,j;k<int(row.size());k=j) {
            for(j=k+1;j<int(row.size())&&row[k]==row[j];j++){}
            append(row[k],multiplicity*(j-k));
        }
        stack.pop_back();
    }
    void all(){
        f<<h.free<<" "<<(h.right.n*m.fee.step+h.left.cost-h.left.n*m.fee.step)<<"\n";
        int j=0;
        for(int i=0;i<m.size();i++)if(h.lo[i]!=h.hi[i]) {
            f<<i<<" "<<m.fee.price(m.a[i].span)<<"\n";
            id[i]=j++;
        }
        for(int i=0;i<m.size();i++)if(id[i]>=0&&h.right.reach[i])append(i,h.right.reach[i]);
        assert(amount==(h.left.n-h.right.n)*m.fee.step);
    }
};
int main(int argc,char** argv){
    if(argc<3)return 1;
    cout<<"block,n,free,rows,nnz,longest,price\n";
    for(int i=0;i<(argc>3?atoi(argv[3]):431);i++){
        auto c=diag::read(stem(argv[1],i));Order d;d.load(c);
        Builder u(d);u.build(false,1);
        Mesh t(u);Model m(t);Reduction q(m);q.settle();q.split();
        for(auto& a:q.next)std::sort(a.begin(),a.end());
        Writer w(q,stem(argv[2],i)+".paths");w.all();
        cout<<i<<","<<m.n<<","<<q.free<<","<<w.count<<","<<w.nnz<<","<<w.length<<","<<w.amount<<"\n";
    }
}
