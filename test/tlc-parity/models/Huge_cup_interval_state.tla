---- MODULE Huge_cup_interval_state ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..1000001) \cup {0}
Next == UNCHANGED x
====
