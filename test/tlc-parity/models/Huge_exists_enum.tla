---- MODULE Huge_exists_enum ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == \E i \in {j : j \in 1..1000001} : TRUE
====
