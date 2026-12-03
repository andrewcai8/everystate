---- MODULE Huge_fcn_1000001_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = [j \in {1} |-> {i : i \in 1..1000001}]
====
