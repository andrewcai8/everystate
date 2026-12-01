---- MODULE SetBoundActionPropertyBehaviour ----
\* A step whose action property counts a filter of SUBSET (1..20) keeping its 1,048,576 sets: TLC 1.7.4 fails building it
\* (Cardinality), reports the property's evaluation failed and prints the behaviour, as it does for an invariant; only
\* where it computes a state or its successors does it report the set without one.
EXTENDS Naturals, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = IF x = 0 THEN 1 ELSE x
P == [][x' = 0 \/ Cardinality({s \in SUBSET (1..20) : TRUE}) > 0]_x
====
