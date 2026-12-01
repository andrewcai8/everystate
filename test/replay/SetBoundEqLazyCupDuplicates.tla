---- MODULE SetBoundEqLazyCupDuplicates ----
\* {1} compared with SUBSET (1..19) \cup SUBSET (1..19): TLC 1.7.4 builds the union to compare it, its duplicates
\* counted, and fails; 0.4.1 answered.
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
Inv == x = 0 \/ (~({1} = ((SUBSET (1..19)) \cup (SUBSET (1..19)))))
====
