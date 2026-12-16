Write a program that reads a maze from standard input and finds the shortest path from the
start point ’S’ to the end point ’E’.
Program Specifications:

       • Input Format:
           – The first line contains two integers, R and C, representing the number of rows and
             columns.
           – The following R lines contain C characters representing the maze:
               * # represents a wall (impassable).
               * . represents an open path.
               * S represents the starting position.
               * E represents the exit.
       • Algorithm Requirements:
           – Implement a Breadth-First Search (BFS) to guarantee the shortest path is found.
           – You must maintain a queue of coordinates and a mechanism to track visited cells to
             avoid infinite loops.
       • Constraints and Logic:
           – Movement is restricted to four directions: Up, Down, Left, and Right (no diagonals).
           – The program must detect if no path exists between ’S’ and ’E’.
           – Max maze dimensions: 50x50.
       • Output:
           – If a path is found, print the length of the shortest path (number of steps).

            – Print the maze again, replacing the . characters on the optimal path with asterisks *.
            – If no path exists, print "No path found".

Example Input: 5 5 S . . # . # . # . . . . . . . # # # # . . . . E
Example Output: Shortest Path: 8 steps S * * # . # * # . . . * * * . # # # * . . . . E
