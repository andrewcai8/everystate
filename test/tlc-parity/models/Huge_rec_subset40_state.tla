---- MODULE Huge_rec_subset40_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = [a : SUBSET (1..40)]
Next == UNCHANGED x
====
