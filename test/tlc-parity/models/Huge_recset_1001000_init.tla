---- MODULE Huge_recset_1001000_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = [a : 1..1000, b : 1..1001]
Next == UNCHANGED x
====
