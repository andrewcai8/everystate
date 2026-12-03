---- MODULE Huge_recset_1000000_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = [a : 1..1000, b : 1..1000]
Next == UNCHANGED x
====
