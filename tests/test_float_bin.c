#include <assert.h>

void float_fun(){
    float f = 2.0;
    float f2 = 3.0;
    float f3 = f + f2 + 1.0;
    assert(f3 == 6.0);

    float f4 = f - 1.0;
    assert(f4 == 1.0);

    float f5 = -f;
    assert(f5 == -2.0);

    float f6 = f * f5;
    assert(f6 == -4.0);

    float f7 = f2 / f;
    assert(f7 == 1.5);
}

void double_fun(){
    double d = 2.0;
    double d2 = 3.0;
    double d3 = d + d2 + 1.0;
    assert(d3 == 6.0);

    double d4 = d - 1.0;
    assert(d4 == 1.0);

    double d5 = -d;
    assert(d5 == -2.0);

    double d6 = d * d5;
    assert(d6 == -4.0);

    double d7 = d2 / d;
    assert(d7 == 1.5);
}

int main(){
    float_fun();
    double_fun();
}