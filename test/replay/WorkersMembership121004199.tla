---- MODULE WorkersMembership121004199 ----
\* replay-fuzz --seed 121 --from 3836 --n 1: membership in a lazy set held in a state, which TLC fails on. With
\* workers, which serialize the state and read it back, it must fail as with one worker (upstream sync, phase 1).
EXTENDS Naturals, FiniteSets, TLC
VARIABLES x, y
Init == x \in 0..0 /\ y = IF x = 0 THEN (({0} \X {0})) \cap (({0} \X {0})) ELSE {}
Next ==
  \/ /\ x = 0 /\ {0} \notin y /\ x' = 1 /\ y' = y
  \/ /\ x = 1 /\ UNCHANGED <<x, y>>
Inv == (x = 0 => y # {}) /\ (x # 1)
====
