---- MODULE Huge_cross_eq_cross ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == (1..1000) \X (1..1001) = (1..1000) \X (1..1001)
====
