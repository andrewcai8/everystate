---- MODULE PrintFingerprintFailedFilter ----
\* A successor holding SUBSET F, F a filter that prints and fails: its fingerprint fails, and the behaviour
\* prints it as written without evaluating F again (0.4.1 printed three times, ff01563 twice).
EXTENDS Naturals, TLC
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = SUBSET {a \in SUBSET {1} : PrintT("ONCE") /\ 1 = "boom"})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
