#include <assert.h>

// TODO : add asserts in all of tests

int printf(const char* format, ...);

int main(){
    short a = 2;
    short b = 3;
    short c = a + b;
    assert(c == 5);

    short a_minus = -2;
    short b_minus = 3;
    int c_minus = a_minus - b_minus;
    assert(c_minus == -5);

    long a2 = 6;
    long b2 = 3;
    long c2 = a2 / b2;
    assert(c2 == 2);

    unsigned int a3 = 4;
    unsigned int b3 = 3;
    unsigned int c3 = a3 % b3;
    assert(c3 == 1);
}