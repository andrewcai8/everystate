---- MODULE Huge_cross_1001000_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..1000) \X (1..1001)
Next == UNCHANGED x
====
