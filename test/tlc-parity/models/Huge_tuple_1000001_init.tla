---- MODULE Huge_tuple_1000001_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = <<{i : i \in 1..1000001}>>
Next == UNCHANGED x
====
