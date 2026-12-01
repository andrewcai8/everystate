---- MODULE StepCacheMemberRecord ----
\* As StepCacheMemberTuple, with a record.
EXTENDS Naturals
VARIABLES x, y
Init == (x = {"a", "b"} \/ x = [a |-> 10]) /\ y = 0
Next == IF "a" \in x THEN y' = 1 /\ UNCHANGED x ELSE UNCHANGED <<x, y>>
====
