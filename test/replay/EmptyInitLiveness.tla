---- MODULE EmptyInitLiveness ----
\* Liveness when the initial predicate has no state.
VARIABLE x
Init == FALSE
Next == x' = 1
Spec == Init /\ [][Next]_x
Prop == <>(x = 1)
====
