---- MODULE Huge_filter_1000000_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = {i \in 1..1000000 : TRUE}
====
