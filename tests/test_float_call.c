#include <assert.h>

int printf(const char* format, ...);

void print_float(float f){
    assert(f == 2.0);
    printf("%f\n", f);
}

void a_lot_of_args(float a1, double a2, double a3, float f4){}

int main(){
    float f = 2.0;
    print_float(f);
}