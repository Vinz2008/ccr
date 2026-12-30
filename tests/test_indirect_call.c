#include <assert.h>

int f(int arg){
    return arg + 2;
}

int main(int argc, char** argv){
    int (*f2)(int) = f;
    int res = f2(2);
    assert(res == 4);
    return 0;
}