---- MODULE Huge_subset_19_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = SUBSET (1..19)
Next == UNCHANGED x
====
