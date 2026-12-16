Write a C program that performs addition on two positive integers represented as
strings in a given base n, where 2 ≤ n ≤ 10. The result should be returned in the same base.
Input Specification:
  - The program reads three space-separated strings from stdin: the base $n$,
      followed by two strings $S_1$ and $S_2$ representing the numbers.
  - Each string $S_1$ and $S_2$ can be up to 256 characters long.

  Logic and Constraints:
  1. Validation:
      - If the base $n$ is not between 2 and 10, print "Error: Invalid Base" and
      terminate.
      - If any digit in $S_1$ or $S_2$ is greater than or equal to $n$, print "
      Error: Invalid Digit" and terminate.
  2. Addition:
      - Perform the addition using a manual carry-over method (column-by-column)
      to accommodate the 256-character length.
      - The addition is performed in the specified base $n$ (e.g., in base 8, $7 +
       1 = 10$).
  3. Formatting:
      - The output should be a single string representing the sum.

Example:
  Input: 8 77 1
  Output: 100

  Input: 2 110 11
  Output: 1001
