---- MODULE SpillSubsetGuard ----
EXTENDS Naturals
VARIABLES x, y

Init == x \in 0..1024 /\ y = 0

Next ==
  \/ /\ x = 1024
     /\ LET s == SUBSET {1, 2}
        IN (\E e \in s : 1 \in e) /\ x' = 1025 /\ y' = s
  \/ /\ x = 1025 /\ x' = 1026 /\ y' = 0
  \/ /\ x = 1026 /\ x' = 1027 /\ y' = 0
  \/ /\ x < 1024 /\ x' = x /\ y' = 0
  \/ /\ x = 1027 /\ x' = x /\ y' = 0

View == x
Inv == x # 1027
====
