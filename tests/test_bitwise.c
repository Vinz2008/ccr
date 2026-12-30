#include <assert.h>

int main(){
    int a = 3 & 2;
    assert(a == 2);
    
    int b = 4 | 3;
    assert(b == 7);

    int c = 5 ^ 3;
    assert(c == 6);

    int d = ~1;
    assert(d == -2);

    int e = 1 << 10;
    assert(e == 1024);

    unsigned int s = 3;
    int e2 = 1 << s;
    assert(e2 == 8);

    int f = 8 >> 1;
    assert(f == 4);
}