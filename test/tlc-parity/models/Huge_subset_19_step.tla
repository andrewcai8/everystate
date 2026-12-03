---- MODULE Huge_subset_19_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = SUBSET (1..19)
====
