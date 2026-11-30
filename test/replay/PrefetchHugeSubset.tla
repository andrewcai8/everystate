---- MODULE PrefetchHugeSubset ----
\* The first successor violates Inv: the second, SUBSET of 25 numbers, is never fingerprinted, so its 33
\* million subsets are never built.
EXTENDS Naturals
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {})
        \/ (x = 0 /\ x' = 2 /\ y' = SUBSET (1..25))
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x # 1
====
