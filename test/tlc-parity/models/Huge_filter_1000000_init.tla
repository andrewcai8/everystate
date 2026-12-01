---- MODULE Huge_filter_1000000_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = {i \in 1..1000000 : TRUE}
Next == UNCHANGED x
====
