---- MODULE Huge_in_subset20 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == {1} \in SUBSET (1..20)
====
