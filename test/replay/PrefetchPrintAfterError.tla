---- MODULE PrefetchPrintAfterError ----
\* The first successor cannot be fingerprinted (y' = Nat): the search fails there, and the second,
\* whose filter prints when it is fingerprinted, is never fingerprinted.
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = Nat)
        \/ (x = 0 /\ x' = 2 /\ y' = {a \in SUBSET {1} : PrintT("AFTER_ERR_PRINT") /\ TRUE})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
