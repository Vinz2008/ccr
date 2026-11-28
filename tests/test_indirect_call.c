int f(int arg){
    return arg + 2;
}

int main(int argc, char** argv){
    int (*f2)(int) = f;
    return f2(2);
}