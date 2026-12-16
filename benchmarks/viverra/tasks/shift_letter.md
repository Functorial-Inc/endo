Write a program that reads a single line of text from stdin and prints a new string where
every alphabetic character is shifted to the next letter in the alphabet.
On each execution:

       • The program must read the input until a newline character or EOF is encountered.
       • For each character:
           1. If the character is a lowercase letter (a–z), replace it with the next letter in the alphabet.
              If the character is ’z’, it should wrap around to ’a’.
           2. If the character is an uppercase letter (A–Z), replace it with the next letter in the
              alphabet. If the character is ’Z’, it should wrap around to ’A’.
           3. Non-alphabetic characters (digits, punctuation, spaces) must remain unchanged.
       • The program should handle input strings up to 1024 characters in length.
       • If the input exceeds 1024 characters, the program should print an error message "Input too
         long" and terminate with a non-zero exit code.

Example:
  Input: "Abc-123 z!"
  Output: "Bcd-123 a!"
