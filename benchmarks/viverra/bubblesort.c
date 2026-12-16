#include <stdio.h>
#define CAP 100

/* Inputs are decimal tokens representable as int. */
static void display(const int a[], int n) {
    for (int i = 0; i < n; ++i) {
        printf(" %d", a[i]);
    }
    printf("\n");
}

static int sort(int a[], int n) {
    int swaps = 0;
    for (int pass = 1; pass < n; ++pass) {
        int changed = 0;
        for (int j = 0; j < n - pass; ++j) {
            if (a[j] > a[j + 1]) {
                int tmp = a[j];
                a[j] = a[j + 1];
                a[j + 1] = tmp;
                ++swaps;
                changed = 1;
            }
        }
        printf("Pass %d:", pass);
        display(a, n);
        if (!changed) break;
    }
    return swaps;
}

int main(void) {
    int n, a[CAP], original[CAP];
    if (scanf("%d", &n) != 1 || n < 1 || n > CAP) return 1;
    for (int i = 0; i < n; ++i) {
        if (scanf("%d", &a[i]) != 1) return 1;
        original[i] = a[i];
    }
    int total = sort(a, n);
    for (int i = 0; i < n; ++i) {
        int before = 0, after = 0;
        for (int j = 0; j < n; ++j) {
            before += original[j] == original[i];
            after += a[j] == original[i];
        }
        (void)before;
        (void)after;
    }
    printf("Sorted Array:");
    display(a, n);
    printf("Total Swaps: %d\n", total);
    return 0;
}
