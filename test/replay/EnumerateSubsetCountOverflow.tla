---- MODULE EnumerateSubsetCountOverflow ----
\* SUBSET of a product whose count passes an int: TLC counts the base before it enumerates it and fails
\* there; ef6e0d8 enumerated the 10,000,000,000 tuples.
EXTENDS Naturals, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in SUBSET ((1..100000) \X (1..100000)) : TRUE
====
