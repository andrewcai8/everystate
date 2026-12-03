---- MODULE IntervalSizeCardinality ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0 /\ PrintT(Cardinality(0..2147483647))
====