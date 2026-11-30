---- MODULE LivenessCommand ----
\* A temporal property runs a command when it is checked. A second search would run it again: wherever
\* the specification runs a command or writes a file (its constants, the actions it is split into, its
\* symmetry, its temporal properties), the run notes it, and a behaviour of states that were dropped, or
\* that workers found, is not printed from a new search. With every state kept it is printed from them,
\* as 0.4.1 printed it.
EXTENDS Naturals, IOUtils
VARIABLES x
Init == x \in 0..5
Next == x' = (x + 1) % 6
Spec == Init /\ [][Next]_x
Live == <>(x = 0 /\ IOExec(<<"sh", "-c", "echo live_ran >> side.log">>).exitValue = 999)
====
