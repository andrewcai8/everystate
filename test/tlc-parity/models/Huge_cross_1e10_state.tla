---- MODULE Huge_cross_1e10_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..100000) \X (1..100000)
Next == UNCHANGED x
====
