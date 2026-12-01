---- MODULE Huge_enum_exact ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality({i : i \in 1..1000000}) = 1000000
====
