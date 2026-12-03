---- MODULE Huge_fcn_1000001_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = [j \in {1} |-> {i : i \in 1..1000001}]
Next == UNCHANGED x
====
