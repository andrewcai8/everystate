---- MODULE SetBoundCapOverLazyCupUnder ----
\* As SetBoundCapOverLazyCup with SUBSET (1..18): 524,288 elements with their duplicates, which TLC 1.7.4 builds,
\* so it answers.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == Cardinality(((SUBSET (1..18)) \cup (SUBSET (1..18))) \cap (SUBSET (1..18))) = 262144
====
