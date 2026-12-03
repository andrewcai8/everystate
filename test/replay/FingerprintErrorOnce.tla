---- MODULE FingerprintErrorOnce ----
\* A successor whose set filter prints and fails when fingerprinted: the error is reported once the filter
\* has run once (it was fingerprinted again, printing twice).
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {a \in SUBSET {1} : PrintT("ONCE") /\ 1 = "boom"})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
