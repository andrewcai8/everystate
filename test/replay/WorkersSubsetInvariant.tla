---- MODULE WorkersSubsetInvariant ----
EXTENDS Naturals
VARIABLES x, y, z

S == SUBSET {1, 2}
Warm == \E a \in 1..1500 : \E b \in 1..1500 : a = 1500 /\ b = 1500

Init ==
  /\ Warm
  /\ x \in 0..200
  /\ y = 0
  /\ z = 0

Next ==
  \/ /\ x = 0 /\ x' = 1000 /\ y' = 0 /\ z' = 0
  \/ /\ x \in 1..130 /\ x' = 1000 /\ y' = 0 /\ z' = 1
  \/ /\ x \in 131..200 /\ x' = x + 2000 /\ y' = 0 /\ z' = 0
  \/ /\ x = 1000 /\ x' = 1000 /\ y' = 0 /\ z' = 0
  \/ /\ x \in 2131..2199 /\ x' = x /\ y' = 0 /\ z' = 0
  \/ /\ x = 2200 /\ x' = 3000 /\ y' = S /\ z' = 0
  \/ /\ x = 3000 /\ x' = 3001 /\ y' = 0 /\ z' = 0
  \/ /\ x = 3001 /\ x' = 3002 /\ y' = 0 /\ z' = 0
  \/ /\ x = 3002 /\ x' = 3002 /\ y' = 0 /\ z' = 0

View == x
Inv ==
  /\ (z = 1 => \E a \in S : TRUE)
  /\ x # 3002
====
