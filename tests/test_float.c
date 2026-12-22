int printf(const char* format, ...);

void print_float(float f){
    printf("%f\n", f);
}

int main(){
    float f = 2.0;
    float f2 = f;
    print_float(f);
    double d = 2.0;
    // TODO
}