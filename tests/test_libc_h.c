// TODO
#include <stddef.h>
// #include <stdio.h>

int f(int arg){
    return 2 * arg + 2;
}

int main(){
    int a = 3;
    int b = f(a);
    size_t c = 4;
    return b;
}