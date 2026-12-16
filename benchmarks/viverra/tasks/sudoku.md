Write a program that implements a playable 4×4 Sudoku game. The board is 4×4, using
digits 1–4. The program starts with a partially filled puzzle (hardcoded).
On each turn:

      • Display the board.
      • Prompt the user to enter row, column, and value (each in 1–4).
      • A move is invalid if:
          1. The position is outside the board
          2. The value is not in 1–4
          3. The cell is pre-filled
          4. The value already appears in the same row, column, or 2×2 subgrid
      • Invalid moves print an error message and do not change the board.
      • The game ends when the board is full and all Sudoku rules are satisfied, at which point the
        program prints a success message and terminates.
