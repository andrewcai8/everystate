---- MODULE PrefetchHugeInterval ----
\* The first successor violates Inv: the second, an interval of ten billion numbers, is never
\* fingerprinted, so nothing walks through it.
EXTENDS Naturals
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {})
        \/ (x = 0 /\ x' = 2 /\ y' = 1..10000000000)
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x # 1
====
