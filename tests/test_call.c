#include <assert.h>

// TODO : in the tests, add separate abichecker tests (either write in python for ex ? to test a lot of different combinations of types and test if when passing it to c code compiled by gcc and returning it, it keeps its value)

int f(int arg){
    return 2 * arg + 4 + (-2);
}

int putchar(int ch);

int main(int argc, char** argv){
    int a = 3;
    int b = f(a);
    assert(b == 8);
    putchar('a');
    return b;
}