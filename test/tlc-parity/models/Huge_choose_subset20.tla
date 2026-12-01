---- MODULE Huge_choose_subset20 ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == (CHOOSE s \in SUBSET (1..20) : TRUE) = {}
====
