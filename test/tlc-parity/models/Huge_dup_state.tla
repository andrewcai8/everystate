---- MODULE Huge_dup_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = {i % 2 : i \in 1..1000001}
Next == UNCHANGED x
====
