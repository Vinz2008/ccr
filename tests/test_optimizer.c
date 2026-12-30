#include <assert.h>

int main(){
    if (1 == 3){
        3 + 5;
    }
    12 * 7;
    int res = (3 * 5) + (8 / 3) % 2;
    assert(res == 15);
}