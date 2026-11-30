---- MODULE PrefetchPrintAfterViolation ----
\* The first successor violates Inv: the second, whose filter prints when it is fingerprinted, is never
\* fingerprinted (TLC 1.7.4 prints nothing either).
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {})
        \/ (x = 0 /\ x' = 2 /\ y' = {a \in SUBSET {1} : PrintT("SHOULD_NOT_PRINT") /\ TRUE})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x # 1
====
