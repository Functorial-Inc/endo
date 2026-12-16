Write a program that reads an adjacency matrix of an undirected graph
and identifies all its connected components.
The program should read from stdin:

       • An integer V , representing the number of vertices (1 ≤ V ≤ 100).
       • V × V integers (0 or 1) representing the adjacency matrix.

Constraints and Logic:

      1. Input Validation:
            • The adjacency matrix must be symmetric. If A[i][j] ̸= A[j][i], print "Invalid adjacency
              matrix" and terminate.
      2. Output:
            • For each connected component, print the vertex indices (0-indexed) on a new line,
              sorted in ascending order.
            • The components themselves should be printed in the order their first vertex was discovered.

Example Input:
    4
    0 1 0 0
    1 0 0 0
    0 0 0 1
    0 0 1 0

Example Output:
    Component 1: 0 1
    Component 2: 2 3
