Write a C program that reads an adjacency matrix for an unweighted graph and
finds the shortest path between two specified vertices using Breadth-First Search (BFS).
The program should read from stdin:

       • An integer V , representing the total number of vertices (2 ≤ V ≤ 100).
       • A V × V matrix of integers (0 or 1) representing the adjacency matrix, where 1 indicates an
         edge and 0 indicates no edge.
       • Two integers, start and end, representing the source and destination vertex indices (0-indexed).

Constraints and Logic:

      1. Input Validation:
            • If start or end are outside the range [0, V − 1], print "Error: Invalid vertex index"
              and terminate.
            • If V is less than 2 or greater than 100, print "Error: Invalid graph size" and terminate.
      2. Shortest Path Logic:
            • Use a queue-based BFS to explore the graph starting from the start vertex.
            • Maintain a visited array to avoid cycles and a parent array (initialized to -1) to
              track the path taken to reach each vertex.
            • Since the graph is unweighted, the first time the end vertex is reached, the path found
              is guaranteed to be the shortest.
      3. Output:
            • If a path exists, print "Path: " followed by the sequence of vertices separated by arrows
              (e.g., 0 -> 2 -> 3).
            • If no path exists between the two vertices, print "No path found".

Example Input:
  4
  0 1 1 0
  1 0 0 1
  1 0 0 1
  0 1 1 0
  0 3

Example Output:
  Path: 0 -> 1 -> 3
