---- MODULE PrintFingerprintFailedFilterCup ----
\* As PrintFingerprintFailedFilterExec, F in a union.
EXTENDS Naturals, TLC, IOUtils
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {a \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0 /\ 1 = "boom"} \cup {1})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
