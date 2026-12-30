#include <assert.h>

int main(){
    float f = 2.0;
    assert(f == 2.0);

    double zero = 0.0;
    assert(zero == 0.0);

    float f2 = f;
    assert(f2 == 2.0);

    double d = 2.0;
    assert(d == 2.0);
}