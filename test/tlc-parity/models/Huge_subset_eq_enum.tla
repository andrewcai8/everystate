---- MODULE Huge_subset_eq_enum ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == SUBSET (1..20) # {{}}
====
