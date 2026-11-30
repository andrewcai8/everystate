---- MODULE StepCacheDeep ----
EXTENDS Naturals
VARIABLES x, y, z

Init ==
  /\ x \in 0..260
  /\ y = IF x = 0 THEN 1..3 ELSE IF x = 1 THEN {1, 2, 3} ELSE {x + 10}
  /\ z = {}

Next ==
  \/ /\ z = {} /\ z' = y /\ UNCHANGED <<x, y>>
  \/ /\ x = 1 /\ z # {} /\ x' = 1000 /\ y' = {} /\ z' = {9}
  \/ /\ x = 1000 /\ x' = 1001 /\ y' = {} /\ z' = {9}
  \/ /\ x = 1001 /\ x' = 1002 /\ y' = {} /\ z' = {9}
  \/ /\ x # 1 /\ x # 1000 /\ x # 1001 /\ z # {} /\ UNCHANGED <<x, y, z>>

Inv == x # 1002
====
