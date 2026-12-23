int printf(const char* format, ...);

int main(){
    for (int i = 0; i < 10; i++){
        if (i == 8){
            break;
        }
        printf("%d\n", i);
    }

    int j = 0;
    while (j < 10){
        if (j == 7){
            break;
        }
        printf("%d\n", j);
        j++;
    }

    int k = 0;
    do {
        if (k == 3){
            break;
        }
        printf("%d\n", k);
        k++;
    } while (k < 10);
}