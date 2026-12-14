int putchar(int ch);

int main(){
    int i = 0;
    do {
        putchar('0' + i);
        i++;
    } while (i < 19);
    putchar('\n');
    return 0;
}