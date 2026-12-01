---- MODULE Huge_cup_1000001_step ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, b
Init == x = 0 /\ b = FALSE
Next == ~b /\ b' = TRUE /\ x' = (1..500000) \cup (500001..1000001)
====
