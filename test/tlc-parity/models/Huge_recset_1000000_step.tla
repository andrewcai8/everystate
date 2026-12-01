---- MODULE Huge_recset_1000000_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = [a : 1..1000, b : 1..1000]
====
