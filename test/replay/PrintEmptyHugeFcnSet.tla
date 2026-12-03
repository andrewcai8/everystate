---- MODULE PrintEmptyHugeFcnSet ----
\* The functions from a huge domain into an empty range, printed in the behaviour: {} without the domain
\* enumerated (TLC 1.7.4 builds the domain to print it, and loses the behaviour when it runs out of memory).
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init == x = 0 /\ y = [(SUBSET (1..25)) -> {}]
Next == x = 0 /\ x' = 1 /\ y' = y
Inv == x # 1
====
