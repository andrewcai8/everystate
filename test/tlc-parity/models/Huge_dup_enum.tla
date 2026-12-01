---- MODULE Huge_dup_enum ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == {i % 2 : i \in 1..1000001} = {0, 1}
====
