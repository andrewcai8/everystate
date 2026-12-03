---- MODULE StepCacheMemberFcn ----
\* As StepCacheMemberTuple, with a function.
EXTENDS Naturals, TLC
VARIABLES x, y
Init == (x = {0, 1} \/ x = (0 :> 10)) /\ y = 0
Next == IF 0 \in x THEN y' = 1 /\ UNCHANGED x ELSE UNCHANGED <<x, y>>
====
