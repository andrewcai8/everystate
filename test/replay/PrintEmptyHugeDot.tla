---- MODULE PrintEmptyHugeDot ----
\* As PrintEmptyHugeCross, writing the state graph (-dump dot) with every state printed.
EXTENDS Naturals, TLC
VARIABLES x, y
View == x
Init == x = 0 /\ y = (SUBSET (1..25)) \X {}
Next == x = 0 /\ x' = 1 /\ y' = y
Inv == x # 1
====
