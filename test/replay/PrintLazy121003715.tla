---- MODULE PrintLazy121003715 ----
\* replay-fuzz --seed 121 --from 3352 --n 1: z' = y, where y is a lazy set in one initial state and the same set
\* written out in another, and a later step reads ToString(z). TLC prints both as their elements; a print of
\* the lazy form gave another verdict than TLC's (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y, z, f
Init ==
  /\ x \in 0..100
  /\ y = IF x = 1 THEN [{0} -> {1, 2}] ELSE IF x = 0 THEN {(0 :> 1), (0 :> 2)} ELSE {x + 10}
  /\ z = 0 /\ f = 0
Next ==
  \/ /\ f = 0 /\ z' = y /\ x' = x /\ y' = y /\ f' = 1
  \/ /\ x = 1 /\ f = 1 /\ ToString(z) = "[{0} -> {1, 2}]" /\ x' = 1000 /\ y' = y /\ z' = 0 /\ f' = 1
  \/ /\ x = 1000 /\ x' = 1001 /\ y' = {} /\ z' = 0 /\ f' = 1
  \/ /\ x = 1001 /\ x' = 1002 /\ y' = {} /\ z' = 0 /\ f' = 1
  \/ /\ x = 1002 /\ x' = 1003 /\ y' = {} /\ z' = {9} /\ f' = 1
  \/ /\ x # 1 /\ x < 1000 /\ f = 1 /\ UNCHANGED <<x, y, z, f>>
  \/ /\ x = 1003 /\ UNCHANGED <<x, y, z, f>>
Inv == x # 1003
View == <<x, f>>
====
