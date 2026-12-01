---- MODULE Huge_cross_1000000_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = (1..1000) \X (1..1000)
====
