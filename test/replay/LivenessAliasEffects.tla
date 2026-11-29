---- MODULE LivenessAliasEffects ----
\* The same for a liveness violation, whose states the search keeps in every mode.
EXTENDS Naturals, TLC, IOUtils
VARIABLES x
Init == x \in 0..5
Next == x' = (x + 1) % 6
Spec == Init /\ [][Next]_x
Live == <>(x = 99)
Alias == [x |-> x, p |-> PrintT(<<"live-alias", x>>),
          r |-> IF x = 0 THEN IOExec(<<"sh", "-c", "echo live_alias >> side.log">>).exitValue ELSE 0]
====
