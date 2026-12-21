#include <assert.h>
#include <stddef.h>
#include <string.h>

// TODO : need to implement floats
// #include <complex.h>

// TODO : need to implement structs
// #include <locale.h>
// #include <stdlib.h>

// TODO : strange parsing error, investigate
//#include <errno.h>

// TODO : need to implement enums
// #include <fenv.h>

// TODO : need arrays
// #include <setjmp.h>

// TODO : for all of these, need to implement arrays and having structs when using type (for ex in a typedef)
// #include <ctype.h>
// #include <inttypes.h>
// #include <stdio.h>
// #include <signal.h>
// #include <stdint.h>
// #include <time.h>

int f(int arg){
    return 2 * arg + 2;
}

int main(){
    int a = 3;
    int b = f(a);
    size_t c = 4;
    return b;
}