---- MODULE WorkersFunctionSetRecord ----
EXTENDS Naturals
VARIABLES x, y, z

S == [{1, 2} -> {0, 1}]

Init ==
  /\ x \in 0..20
  /\ y = 0
  /\ z = 0

Next ==
  \/ /\ x = 0 /\ x' = 100 /\ y' = 0 /\ z' = 0
  \/ /\ x \in 1..19 /\ x' = 100 /\ y' = 0 /\ z' = 1
  \/ /\ x = 20 /\ x' = 200 /\ y' = 0 /\ z' = 0
  \/ /\ x = 100 /\ x' = 100 /\ y' = 0 /\ z' = 0
  \/ /\ x = 200 /\ x' = 201 /\ y' = [a |-> S] /\ z' = 0
  \/ /\ x = 201 /\ x' = 202 /\ y' = 0 /\ z' = 0
  \/ /\ x = 202 /\ x' = 203 /\ y' = 0 /\ z' = 0
  \/ /\ x = 203 /\ x' = 203 /\ y' = 0 /\ z' = 0

View == x
Inv ==
  /\ (z = 1 => \E f \in S : TRUE)
  /\ x # 203
====
