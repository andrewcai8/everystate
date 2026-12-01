---- MODULE Huge_cup_ints ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = 0
Next == UNCHANGED x
Inv == Cardinality((1..1000001) \cup {0}) > 0
====
