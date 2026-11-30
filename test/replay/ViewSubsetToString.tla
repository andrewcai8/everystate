---- MODULE ViewSubsetToString ----
EXTENDS Naturals, TLC
VARIABLES x, y, z

Init == x = 0 /\ y = 0 /\ z = 0

Next ==
  \/ /\ x = 0
     /\ LET s == SUBSET {x, 1}
        IN \/ (x' = 0 /\ z' = 1 /\ y' = s)
           \/ (x' = 1 /\ z' = 0 /\ y' = s)
           \/ (x' = 1 /\ z' = 0 /\ y' = {{}, {0}, {1}, {0, 1}})
  \/ /\ x = 1 /\ ToString(y) = "SUBSET {0, 1}" /\ x' = 2 /\ y' = 0 /\ z' = 0
  \/ /\ x = 2 /\ x' = 3 /\ y' = 0 /\ z' = 0
  \/ /\ x = 3 /\ x' = 3 /\ y' = 0 /\ z' = 0

View == x
ActProp == [][z' = 1 => \E a \in y' : TRUE]_<<x, y, z>>
Inv == x # 3
====
