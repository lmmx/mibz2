#include "driver.hpp"
int main(int argc,char** argv){
    if(argc!=3)return 1;
    Inputs e(argv[1]);
    run(e,atoi(argv[2]),Bench<BaseLine<10>>{"base10"},Bench<BaseLine<9>>{"base9"},
        Bench<Prior<9>>{"prior9"},Bench<Fast<10>>{"apply10"},Bench<Fast<9>>{"apply9"});
}
