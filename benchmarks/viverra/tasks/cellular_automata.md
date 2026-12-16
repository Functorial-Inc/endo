Write a C program that performs an infinite simulation of Conway’s Game
of Life on a 2D toroidal grid. The program should continuously update the board and display the
evolution in the terminal.
The program should read from stdin:

       • Two integers R and C, representing the number of rows and columns (max 50x50).
       • R lines of C characters (’.’ for dead, ’#’ for alive) to set the initial state.

Constraints and Logic:

      1. Infinite Loop:
            • After reading the initial state, the program enters an infinite loop.
            • On each iteration:

a. Clear the terminal screen (using printf("\033[H\033[J"); or similar ANSI escape codes). b.
Display the current generation number and the grid state. c. Calculate the next state based on toroidal
rules (edges wrap around). d. A cell lives if it has 2-3 neighbors, and a dead cell is born if it has
exactly 3. e. Wait for 100 milliseconds (using usleep(100000) from <unistd.h>) before the next
iteration.

      1. Memory Management:
           • Use two 2D arrays to manage the current and next states to ensure simultaneous
             updates.
      2. Boundary Logic:
           • For a cell at (r, c), neighbors are calculated using modulo: (r + dr + R) % R and
             (c + dc + C) % C.

Example Input:
  5 5
  .....
  .###.
  .....
  .....
  .....

Output Behavior:
  - The terminal clears and displays the "Blinker" pattern alternating between
      horizontal and vertical states every 100ms indefinitely.
