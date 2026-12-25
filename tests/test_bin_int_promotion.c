#include <assert.h>

int main(){
    short a = 1;
    short b = 2;
    assert(sizeof(int) == sizeof(a + b));

    assert(sizeof(int) == sizeof(-a));

    char c = -10;
    char d = -12;
    assert(sizeof(int) == sizeof(c - d));
}