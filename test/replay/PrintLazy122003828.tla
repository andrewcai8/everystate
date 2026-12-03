---- MODULE PrintLazy122003828 ----
\* replay-fuzz --seed 122 --from 3462 --n 1: z' = y, where y is a lazy set in one initial state and the same set
\* written out in another, and a later step reads ToString(z). TLC prints both as their elements; a print of
\* the lazy form gave another verdict than TLC's (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y, z
Init ==
  /\ x \in 0..300
  /\ y = IF x = 1 THEN [{0} -> {1, 2}] ELSE IF x = 0 THEN {(0 :> 1), (0 :> 2)} ELSE {x + 10}
  /\ z = {}
Next ==
  \/ /\ z = {} /\ z' = y /\ x' = x /\ y' = y
  \/ /\ x = 1 /\ z # {} /\ ToString(z) = "{(0 :> 1), (0 :> 2)}" /\ x' = 1000 /\ y' = {} /\ z' = z
  \/ /\ x = 1000 /\ x' = 1001 /\ y' = {} /\ z' = z
  \/ /\ x = 1001 /\ x' = 1002 /\ y' = {} /\ z' = {}
  \/ /\ x = 1002 /\ x' = 1003 /\ y' = {} /\ z' = {9}
  \/ /\ x # 1 /\ x < 1000 /\ z # {} /\ UNCHANGED <<x, y, z>>
  \/ /\ x = 1003 /\ UNCHANGED <<x, y, z>>
Inv == x # 999
====
