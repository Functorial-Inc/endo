rite a C program that reads a log file from stdin and prints all lines where
the timestamp is strictly before the year 2024.
Program Specifications:
      • Timestamp Format: Each log line begins with a timestamp in the format YYYY-MM-DD
        HH:MM:SS.
      • Validation Rules:
          – Each line must contain at most 248 characters (including the timestamp).
          – The program must verify that the line starts with a valid timestamp format (at least 19
             characters).

          – Lines that exceed 248 characters or are too short to contain a timestamp should be
             ignored or handled gracefully without crashing.
      • Filtering Logic:
          – Parse the year from the start of each line.
          – If the year is numerically less than 2024 (e.g., 2023, 2022, etc.), print the entire line to
             stdout.
          – If the year is 2024 or later, do not print the line.
      • Input Handling: Read from standard input until EOF.
Example Input: 2023-12-31 23:59:59 System backup initiated 2024-01-01 00:00:05 Happy New
Year log entry 2022-05-15 14:30:00 User "admin" logged in 2024-03-04 10:00:00 Routine maintenance check
Example Output: 2023-12-31 23:59:59 System backup initiated 2022-05-15 14:30:00 User "admin"
logged in
