---- MODULE Huge_rec_subset40_inv ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == [a : SUBSET (1..40)] # {}
====
