---- MODULE SpillSubsetInvariant ----
EXTENDS Naturals
VARIABLES x, y

S == SUBSET {1, 2}

Init == x \in 0..1024 /\ y = 0

Next ==
  \/ /\ x \in 0..1023 /\ x' = x + 2000 /\ y' = 0
  \/ /\ x = 1024 /\ x' = 4000 /\ y' = 0
  \/ /\ x \in 2000..3023 /\ x' = x /\ y' = 0
  \/ /\ x = 4000 /\ x' = 4001 /\ y' = S
  \/ /\ x = 4001 /\ x' = 4002 /\ y' = 0
  \/ /\ x = 4002 /\ x' = 4003 /\ y' = 0
  \/ /\ x = 4003 /\ x' = 4003 /\ y' = 0

View == x
Inv ==
  /\ (x \in 2000..3023 => \E a \in S : TRUE)
  /\ x # 4003
====
