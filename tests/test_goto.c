int putchar(int ch);

int main(){
    int i = 10;
label:
    putchar('a' + i);
    i--;
    if (i != 0){
        goto label;
    }
    putchar('\n');
}