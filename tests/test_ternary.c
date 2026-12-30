#include <assert.h>

int main(){
    int a = 2;
    int b = (a == 2) ? 5 : 6;
    assert(b == 5);

    int c = 3;
    int d = (c == 2) ? 3 : 4;
    assert(d == 4);
}