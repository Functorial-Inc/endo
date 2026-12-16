Write a C program that determines the Condorcet winner of an election. A Condorcet
winner is a candidate who wins a head-to-head density comparison against every other candidate.
In other words, for a candidate *i* to be the Condorcet winner, for every other candidate *j*, more
voters must rank *i* above *j* than rank *j* above *i*.
Program Specifications:

      • Input Format:
           – The program should first read an integer n (number of candidates) followed by n strings
             representing the names of the candidates.
           – It should then read an integer v (number of voters).
           – Finally, it should read v lines of input. Each line represents one ballot containing n
             integers, which are the indices (0 to n-1) of the candidates in order of preference (from
             most preferred to least preferred).
      • Logic:
           – Use a 2D array or matrix to track pairwise "wins." For every pair of candidates (A, B),
             count how many voters preferred A over B.
           – After processing all ballots, check if there is a single candidate who defeated every
             other opponent in their respective head-to-head matchups.
      • Constraints:
           – Maximum candidates: 10.
           – Maximum voters: 100.
           – Candidate names: Max 31 characters, no spaces.
      • Output:
           – If a Condorcet winner exists, print "Condorcet Winner: [Name]".
           – If no candidate wins all head-to-head matchups (which can happen in a "Condorcet
             Paradox" or a tie), print "No Condorcet winner".

Example Input: 3 Alice Bob Charlie 3 0 1 2 0 2 1 1 2 0
Example Output: Condorcet Winner: Alice
