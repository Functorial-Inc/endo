#include <stdio.h>
#define CAP 100
int main(void) {
    int n;
    if (scanf("%d", &n) != 1 || n < 1 || n > CAP) return 1;
    return 0;
}
