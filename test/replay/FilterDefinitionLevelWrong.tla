---- MODULE FilterDefinitionLevelWrong ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y, z

D == {e \in SUBSET {0, 1} : TLCGet("level") = 2}

Init == x = 0 /\ y = 0 /\ z = 0

Next ==
  \/ /\ x = 0 /\ x' = 1 /\ y' = (IF {} \in D THEN {1, 2} ELSE 1..2) /\ z' = 0
  \/ /\ x = 1 /\ x' = 2 /\ y' = y /\ z' = Cardinality(D)
  \/ /\ x = 2 /\ x' = 3 /\ y' = y /\ z' = z
  \/ /\ x = 3 /\ UNCHANGED <<x, y, z>>

Inv == x # 3
====
