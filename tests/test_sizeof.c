#include <stddef.h>
#include <assert.h>

int main(){
    size_t s = sizeof(int);
    assert(s == 4);

    size_t s2 = sizeof(s);
    assert(s2 == 8);
    return 0;
}