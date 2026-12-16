Write a program that implements a two-player Connect Four game on a 6×7 grid (6 rows,
7 columns).

      • Player 1 uses ’X’, Player 2 uses ’O’. Player 1 goes first.
      • The board should be initialized as empty (using ’.’ or spaces).

        • The program should on the high level be a loop that iterates for at most MAX_TURN turns
          (e.g., 1000)

On each turn:

        • Display the current state of the board.
        • Prompt the current player to choose a column (1–7).
        • A move is invalid if:
            1. The chosen column is outside the range 1–7.
            2. The chosen column is already full (contains 6 pieces).
        • If a move is invalid, print an error message and prompt the same player again.
        • Gravity Logic: The piece must "fall" to the lowest available row in the chosen column.

Winning and Ending:

        • After each valid move, check if the current player has formed a line of four consecutive
          pieces:
             – Horizontally, vertically, or diagonally (both directions).
        • If a player wins, display the final board, announce the winner (’X’ or ’O’), and terminate.
        • If the board is completely full and no player has four in a row, declare the game a draw and
          terminate.

Example Board Display: . . . . . . . . . . . . . . . . . . . . . . . . X . . . . . O X . . . . O X O . . . 1 2 3 4 5
67
