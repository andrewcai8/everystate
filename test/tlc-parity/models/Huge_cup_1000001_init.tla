---- MODULE Huge_cup_1000001_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = (1..500000) \cup (500001..1000001)
Next == UNCHANGED x
====
