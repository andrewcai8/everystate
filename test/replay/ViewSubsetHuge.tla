---- MODULE ViewSubsetHuge ----
EXTENDS Naturals
VARIABLES x, y
View == x
Init == x = 0 /\ y = SUBSET (1..24)
Next == x' = (x + 1) % 3 /\ y' = y
Inv == {1} \in y
====
