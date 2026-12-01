---- MODULE Huge_tuple_1000001_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = <<{i : i \in 1..1000001}>>
====
