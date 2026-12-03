---- MODULE Huge_map_cross ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality({t[1] : t \in (1..1000) \X (1..1001)}) = 1000
====
