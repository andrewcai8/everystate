---- MODULE StepCacheDeltaExcept ----
\* A filter reading the next state, put in a function by EXCEPT: the step cache records the step as a change,
\* and the filter the change puts in is settled as an assigned value is (it was left reading a state that
\* was gone by the time it was read).
EXTENDS Naturals
VARIABLES x, f
Init == x = 0 /\ f = <<{}>>
Next == \/ (x = 0 /\ x' = 1 /\ f' = [f EXCEPT ![1] = {a \in SUBSET {1} : x' = 1}])
        \/ (x # 0 /\ UNCHANGED <<x, f>>)
====
