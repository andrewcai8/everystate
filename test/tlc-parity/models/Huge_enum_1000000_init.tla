---- MODULE Huge_enum_1000000_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = {i : i \in 1..1000000}
Next == UNCHANGED x
====
