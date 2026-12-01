---- MODULE Huge_union_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = UNION {1..600000, 600001..1000001}
Next == UNCHANGED x
====
