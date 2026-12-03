---- MODULE SetBoundCardinalityLazyCup ----
\* Cardinality of SUBSET (1..19) \cup SUBSET (1..19): TLC 1.7.4's size() builds the union, its duplicates
\* counted, and fails; 0.4.1 answered.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ (Cardinality((SUBSET (1..19)) \cup (SUBSET (1..19))) > 0)
====
