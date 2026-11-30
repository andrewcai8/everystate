---- MODULE FilterDefinitionLevelLost ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y

D == {e \in SUBSET {0, 1} : TLCGet("level") = 2}

Init == x = 0 /\ y = 0

Next ==
  \/ /\ x = 0 /\ x' = 1 /\ y' = IF {} \in D THEN 1 ELSE 0
  \/ /\ x = 1 /\ x' = 2 /\ y' = Cardinality(D)
  \/ /\ x = 2 /\ x' = 3 /\ y' = 0
  \/ /\ x = 3 /\ UNCHANGED <<x, y>>

Inv == x # 3
====
