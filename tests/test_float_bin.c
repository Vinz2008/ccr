void float_fun(){
    float f = 2.0;
    float f2 = 3.0;
    float f3 = f + f2 + 1.0;
    float f4 = f - 1.0;
    float f5 = -f;
    float f6 = f4 * f5;
    float f7 = f2 / f;
}

void double_fun(){
    double d = 2.0;
    double d2 = 3.0;
    double d3 = d + d2 + 1.0;
    double d4 = d - 1.0;
    double d5 = -d;
    double d6 = d4 * d5;
    double d7 = d2 / d;
}

int main(){
    float_fun();
    double_fun();
}