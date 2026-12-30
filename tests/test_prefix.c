#include <assert.h>

int main(){
    int a = 2;
    int b = ++a;
    assert(b == 3);

    int c = --a;
    assert(c == 2);
}