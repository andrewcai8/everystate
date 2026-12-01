---- MODULE Huge_tuple_interval_init ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x
Init == x = <<1..1000001>>
Next == UNCHANGED x
====
