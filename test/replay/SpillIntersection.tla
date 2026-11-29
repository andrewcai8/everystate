---- MODULE SpillIntersection ----
EXTENDS Naturals, FiniteSets
VARIABLES x, y

Init ==
  /\ x \in 0..1100
  /\ y = IF x = 1100 THEN (SUBSET {0, 1}) \cap {} ELSE {}

Next ==
  \/ /\ x = 1100 /\ ~(1 \in y) /\ x' = 1101 /\ y' = {}
  \/ /\ x # 1100 /\ UNCHANGED <<x, y>>

Inv == x = 1100 => Cardinality(y) = 0
====
