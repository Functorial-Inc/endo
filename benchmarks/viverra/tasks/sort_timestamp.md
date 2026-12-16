Write a C program that reads a list of ISO 8601 timestamps with various UTC
offsets, sorts them in chronological order, and prints the sorted list.
The program should read from stdin:
      • An integer N, the number of timestamps (1 <= N <= 100).
      • N lines, each containing a timestamp in the format: YYYY-MM-DDTHH:MM:SS[+/-]HH:MM
Example: 2024-11-15T13:42:07+05:30

  Constraints and Logic:
  1. Normalization:
      - To compare timestamps accurately, the program must normalize each input to
       UTC (Offset +00:00).
      - If the offset is +05:30, subtract 5 hours and 30 minutes from the local
      time to get the UTC time.
      - Handle date rollovers (e.g., 2024-01-01T00:30:00+02:00 becomes 2023-12-31
      T22:30:00 UTC).
  2. Sorting:
      - Sort the timestamps from earliest to latest based on their UTC value.
      - If two timestamps represent the exact same moment in UTC, maintain their
      relative input order (stable sort) or sort by the original string.
  3. Memory and Parsing:
      - Each timestamp string is at most 32 characters.
      - Use a struct to store the original string and its calculated "Unix epoch"
      or normalized components for sorting.
  4. Error Handling:
      - If a timestamp does not follow the format or contains invalid values (e.g., Month 13), print "Invalid Timestamp" and skip it.

  Output:
  - Print each original timestamp string on a new line, sorted chronologically.

Example Input:
  3
  2024-11-15T10:00:00+00:00
  2024-11-15T12:00:00+05:00
  2024-11-15T06:00:00-02:00

Example Output:
  2024-11-15T12:00:00+05:00
  2024-11-15T06:00:00-02:00
  2024-11-15T10:00:00+00:00
