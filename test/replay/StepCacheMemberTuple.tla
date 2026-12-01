---- MODULE StepCacheMemberTuple ----
\* x \in a set read by the step cache in one state, and x a tuple in the next: the cached answer must not
\* stand for the tuple, whose test fails (TLC fails it too).
EXTENDS Naturals
VARIABLES x, y
Init == (x = {1, 2} \/ x = <<10, 20>>) /\ y = 0
Next == IF 1 \in x THEN y' = 1 /\ UNCHANGED x ELSE UNCHANGED <<x, y>>
====
