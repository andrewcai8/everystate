---- MODULE Huge_cross_1000000_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..1000) \X (1..1000)
Next == UNCHANGED x
====
