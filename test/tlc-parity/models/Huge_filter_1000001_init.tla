---- MODULE Huge_filter_1000001_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = {i \in 1..1000001 : TRUE}
Next == UNCHANGED x
====
