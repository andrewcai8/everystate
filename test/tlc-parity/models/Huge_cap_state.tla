---- MODULE Huge_cap_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..2000000) \cap (1..1000001)
Next == UNCHANGED x
====
