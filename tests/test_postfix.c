#include <assert.h>

int main(){
    int a = 2;
    int b = a++;
    assert(b == 2);

    int c = a--;
    assert(c == 3);
}