int main(int argc, char** argv){
    if (argc > 2 && argc <= 4){
        return 5;
    }
    if (argc == 1 || argc == 7){
        return 6;
    }
}