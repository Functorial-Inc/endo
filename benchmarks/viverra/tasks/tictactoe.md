Write a C program that implements a playable two-player Tic-Tac-Toe game for the
command line. The game is played on a 3×3 grid where Player 1 is ’X’ and Player 2 is ’O’.
Requirements:

      • Initialize an empty 3×3 board and display it to the users.
      • Alternatingly prompt Player 1 and Player 2 to enter their move as a pair of integers representing the row and column (1–3).
      • Validate each move based on the following rules:
          1. The row and column must be within the range [1, 3].
          2. The chosen cell must not already be occupied by an ’X’ or ’O’.
      • If a move is invalid, the program must print a descriptive error message and prompt the same
        player to try again without switching turns.
      • After every valid move, the program must check for a win or a draw:
          1. A player wins if they have three of their marks in a horizontal, vertical, or diagonal
             row.
          2. A draw occurs if all 9 cells are filled and no player has won.
      • The game ends immediately when a player wins or a draw is reached, printing the final
        board state and a message announcing the winner (or a draw) before terminating.
      • The program should on the high level be a loop that iterates for at most MAX_TURN turns
        (e.g., 1000)
