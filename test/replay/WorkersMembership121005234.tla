---- MODULE WorkersMembership121005234 ----
\* replay-fuzz --seed 121 --from 4871 --n 1: membership in a lazy set held in a state, which TLC fails on. With
\* workers, which serialize the state and read it back, it must fail as with one worker (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x \in 0..0 /\ y = IF x = 0 THEN (((0..1) \X {0})) \ ({}) ELSE {}
Next ==
  \/ /\ x = 0 /\ ((0 :> 1) \in y \/ TRUE) /\ x' = 1 /\ y' = y
  \/ /\ x = 1 /\ {0} \notin y /\ x' = 2 /\ y' = {}
  \/ /\ x = 2 /\ UNCHANGED <<x, y>>
Inv == (x = 0 => Cardinality(y) >= 0) /\ (x # 2)
View == x
====
