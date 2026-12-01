---- MODULE PrintFingerprintFailedFilterJson ----
\* As PrintFingerprintFailedFilterExec, with -json.
EXTENDS Naturals, TLC, IOUtils
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = SUBSET {a \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0 /\ 1 = "boom"})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
