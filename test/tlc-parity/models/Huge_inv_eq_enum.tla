---- MODULE Huge_inv_eq_enum ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == {i : i \in 1..1000001} # {}
====
