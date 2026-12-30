#include <assert.h>

int a;
int b = 2;
char c = 'a';
const char* s = "test";
unsigned long size = sizeof(int);

int main(){
    assert(b == 2);
    assert(c == 'a');
    // TODO : cmp the s string

    assert(size == sizeof(int));

    a = 3;
    assert(a == 3);

    int l = a;
    assert(l == 3);
}