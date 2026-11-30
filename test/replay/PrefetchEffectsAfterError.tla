---- MODULE PrefetchEffectsAfterError ----
\* The first successor cannot be fingerprinted (y' = Nat): the search fails there, and the second,
\* whose filter prints and runs a command when it is fingerprinted, is never fingerprinted.
EXTENDS Naturals, TLC, IOUtils
VARIABLES x, y
Init == x = 0 /\ y = {}
Next == \/ (x = 0 /\ x' = 1 /\ y' = Nat)
        \/ (x = 0 /\ x' = 2 /\ y' = {a \in SUBSET {1} : PrintT("AFTER_ERR_LEAK") /\ IOExec(<<"sh", "-c", "echo errleak >> side.log">>).exitValue = 0})
        \/ (x # 0 /\ UNCHANGED <<x, y>>)
====
