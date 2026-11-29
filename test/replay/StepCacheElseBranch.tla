---- MODULE StepCacheElseBranch ----
EXTENDS Naturals, TLC
VARIABLES x, y, z

Init ==
  /\ x \in 0..260
  /\ y = IF x = 0 THEN 1..3 ELSE IF x = 1 THEN {1, 2, 3} ELSE {x + 10}
  /\ z = 0

Next ==
  \/ /\ z = 0 /\ z' = y /\ UNCHANGED <<x, y>>
  \/ /\ x = 1 /\ z # 0
     /\ IF ToString(z) = "1..3"
        THEN x' = 1000 /\ y' = 0 /\ z' = 0
        ELSE x' = 1000 /\ y' = 0 /\ z' = 1
  \/ /\ x = 1000 /\ x' = 1001 /\ y' = 0 /\ z' = z
  \/ /\ x # 1 /\ x # 1000 /\ z # 0 /\ UNCHANGED <<x, y, z>>

Inv == x # 1001
====
