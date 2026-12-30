#include <assert.h>

int main(){
    int true_val = 1;
    int false_val = 0;
    
    int and1 = true_val && true_val;
    assert(and1);
    int and2 = true_val && false_val;
    assert(!and2);

    int or1 = true_val || false_val;
    assert(or1);
    int or2 = false_val || false_val;
    assert(!or2); 
}