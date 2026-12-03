---- MODULE Huge_eq_subset20 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == SUBSET (1..20) # {}
====
