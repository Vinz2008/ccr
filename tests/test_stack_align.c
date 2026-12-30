int f(){
    return 0;
}

int main(){
    unsigned long a = 1;
    // TODO : after adding & operator and the good casts, add this
    // assert(((size_t)&a) % 8 == 0);

    char c = 'a';
    unsigned long b = 2;

    // TODO : same
    // assert(((size_t)&b) % 8 == 0);
    f();
}