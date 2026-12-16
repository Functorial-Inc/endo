Write a C program that solves a system of linear equations using Gaussian
elimination with partial pivoting.
The program should:

      • Read an integer n (the number of variables) from stdin.
      • Read an augmented matrix of size n × (n+1) from stdin, where each row contains the
        coefficients of the equation and the constant term.
      • Implement partial pivoting to ensure numerical stability. Before each elimination step, find
        the row with the largest absolute value in the current column and swap it with the current
        row.
      • Perform forward elimination to reach an upper triangular matrix.
      • Perform back substitution to solve for the variables x1 , x2 , . . . , xn .

Constraints and Rules:

     1. Use double for all matrix calculations and variables.
     2. If the absolute value of a pivot element is less than 1e − 9 after attempting to pivot, the
        matrix is considered singular. In this case, print "No unique solution" and terminate the
        program.
     3. The output should display the solution for each variable xi (from i = 1 to n) on a separate
        line, formatted to 4 decimal places (e.g., x1 = 1.2345).
Example Input: 3 2.0 1.0 -1.0 8.0 -3.0 -1.0 2.0 -11.0 -2.0 1.0 2.0 -3.0
Example Output: x1 = 2.0000 x2 = 3.0000 x3 = -1.0000
