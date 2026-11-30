---- MODULE EmptyConstraintLiveness ----
\* Liveness when the constraint leaves no state.
VARIABLE x
Init == x = 0
Next == x' = 1
Spec == Init /\ [][Next]_x
C == FALSE
Prop == <>(x = 1)
====
