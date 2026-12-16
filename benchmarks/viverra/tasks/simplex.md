Write a program that implements the Simplex algorithm to check the satisfiability of a set
of linear equations. The program determines if there exists a non-negative vector x ≥ 0 such that
Ax = b.
The program should read from stdin:
      • Two integers m and n, representing the number of constraints and variables respectively
        (max 10x10).
      • m lines representing the augmented matrix [A|b].
Constraints and Logic:
     1. Initial Tableau: The program should assume the input is in standard form and identify an
        initial basic feasible solution.
     2. Pivoting Rule: Use Bland’s Rule (select the column/row with the lowest index) to prevent
        cycling during pivot operations.
     3. Operations:
           • Perform Gaussian elimination on the pivot element to update the tableau.
           • If a row has all non-positive coefficients but a positive b value, the system is UNSATISFIABLE.
           • If the algorithm terminates with a feasible basis, the system is SATISFIABLE.
     4. Error Handling:
           • Print an error if m or n exceeds 10.
           • Print an error if the input matrix is malformed.
Output:
      • If a solution exists, print "SATISFIABLE" followed by the values of the variables x1 , . . . , xn .
      • If no solution exists, print "UNSATISFIABLE".
Example Input:
  2 4
  1 0 2 1 10
  0 1 3 2 15
