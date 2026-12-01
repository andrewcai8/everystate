---- MODULE Huge_interval_eq ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == (1..1000001) # {1}
====
