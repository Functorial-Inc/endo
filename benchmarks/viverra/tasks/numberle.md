Write a program that implements a "Numberle" game, where the user must guess a
hidden 6-character mathematical equation.
Game Rules:

        • The target is a 6-character string representing a valid mathematical equation (e.g., 2+3=05
          or 9-7==2).
        • For this program, the target equation should be hardcoded (e.g., 4*2=08).
        • The user has 6 attempts to guess the equation.

On each turn:

        • Prompt the user to enter a 6-character guess consisting of digits (0–9), operators (+, -, *, /),
          and an equals sign (=).
        • Validation: A guess is invalid if:
            1. It is not exactly 6 characters long.
            2. It does not contain exactly one ’=’ sign.
            3. The mathematical statement is false (e.g., 2+2=05 is invalid because 2+2 does not equal
               5).
        • If the guess is invalid, print an error message and do not count the turn.

Feedback Logic: After a valid guess, compare it to the target and print a feedback string of 6
characters:

        • G (Green): The character is in the correct position.
        • Y (Yellow): The character is in the equation but in the wrong position.
        • X (Gray): The character is not in the equation at all.

Ending the Game:

      • If the user guesses the equation correctly, print a victory message and the number of tries
        taken.
      • If the user fails to guess the equation within 6 tries, print the correct equation and a "Game
        Over" message.

Example Interaction: Target: 4*2=08 Guess 1: 1+5=06 Feedback: X X X G G X (Only ’=’ and ’0’
are correct/present)
