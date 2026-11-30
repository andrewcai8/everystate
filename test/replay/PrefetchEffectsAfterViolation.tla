---- MODULE PrefetchEffectsAfterViolation ----
\* The first successor violates Inv: the second, whose filter prints and runs a command when it is
\* fingerprinted, is never fingerprinted.
EXTENDS Naturals, TLC, IOUtils
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = {})
        \/ (x = 0 /\ x' = 2 /\ y' = {a \in SUBSET {1} : PrintT("SHOULD_NOT_RUN") /\ IOExec(<<"sh", "-c", "echo leaked >> side.log">>).exitValue = 0})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
Inv == x # 1
====
