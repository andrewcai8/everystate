---- MODULE Huge_cup_ints_in ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == 0 \in ((1..1000001) \cup {0})
====
