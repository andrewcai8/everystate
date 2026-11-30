---- MODULE SpillSubsetActionProperty ----
EXTENDS Naturals
VARIABLES x, y, z

Init == x \in 0..1024 /\ y = 0 /\ z = 0

Next ==
  \/ /\ x = 1024
     /\ LET s == SUBSET {1, x}
        IN \/ (x' = 1024 /\ z' = 1 /\ y' = s)
           \/ (x' = 1025 /\ z' = 0 /\ y' = s)
  \/ /\ x < 1024 /\ x' = x /\ y' = 0 /\ z' = 0
  \/ /\ x = 1025 /\ x' = 1026 /\ y' = 0 /\ z' = 0
  \/ /\ x = 1026 /\ x' = 1027 /\ y' = 0 /\ z' = 0
  \/ /\ x = 1027 /\ x' = 1027 /\ y' = 0 /\ z' = 0

View == x
ActProp == [][z' = 1 => \E a \in y' : TRUE]_<<x, y, z>>
Inv == x # 1027
====
