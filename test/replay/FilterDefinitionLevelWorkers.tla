---- MODULE FilterDefinitionLevelWorkers ----
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y

D == {e \in SUBSET {0, 1} : TLCGet("level") >= 2}

Init == x \in 0..10 /\ y = 0

Next ==
  \/ /\ x = 0 /\ x' = 100 /\ y' = IF {} \in D THEN 1 ELSE 0
  \/ /\ x \in 1..10 /\ x' = 200 + x /\ y' = 0
  \/ /\ x = 100 /\ x' = 101 /\ y' = Cardinality(D)
  \/ /\ x = 101 /\ x' = 102 /\ y' = 0
  \/ /\ x >= 102 /\ UNCHANGED <<x, y>>

Inv == (x = 102 => Cardinality(D) < 0)
====
