---- MODULE Huge_subset_20_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = SUBSET (1..20)
Next == UNCHANGED x
====
