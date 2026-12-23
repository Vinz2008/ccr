int printf(const char* format, ...);

int main(){
    for (int i = 0; i < 10; i++){
        if (i % 2 == 0){
            continue;
        }
        printf("%d\n", i);
    }

    int j = 0;
    while (j < 10){
        if (j % 3 == 0){
            j++;
            continue;
        }
        printf("%d\n", j);
        j++;
    }

    int k = 0;
    do {
        if (k % 4 == 0){
            k++;
            continue;
        }
        printf("%d\n", k);
        k++;
    } while (k < 10);
}