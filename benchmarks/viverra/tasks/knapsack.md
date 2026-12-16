Write a program that implements the Greedy algorithm for the Fractional Knapsack
problem. The program should determine the maximum value that can be carried in a knapsack of a
fixed capacity W by taking items (or fractions of items) with the highest value-to-weight ratio first.
Program Specifications:

       • Input Format:
           – The first line of input contains an integer n (number of items) and a double W (maximum capacity).
           – The following n lines each contain two doubles: v (value) and w (weight) for that item.
       • Logic and Constraints:
           – Calculate the density (value/weight) for each item.
           – Sort the items in descending order based on their density.
           – If an item fits completely, add its full value and weight to the knapsack.
           – If an item does not fit completely, take the remaining fractional portion to fill the
             knapsack to exactly W and stop.

           – Handle cases where weight might be zero to avoid division errors.
      • Output:
           – Print the total maximum value formatted to two decimal places.
           – Print the breakdown of each item used: its original index, the amount of weight taken
             from that item, and its value contribution.

Example Input: 3 50 60 10 100 20 120 30
Example Output: Total Value: 240.00 Item 1: Weight 10.00, Value 60.00 Item 2: Weight 20.00,
Value 100.00 Item 3: Weight 20.00, Value 80.00
