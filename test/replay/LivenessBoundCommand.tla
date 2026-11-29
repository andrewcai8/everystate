---- MODULE LivenessBoundCommand ----
\* A temporal property quantifies over a set computed by a command, before the search. A second search
\* would run it again: wherever the specification runs a command or writes a file (its constants, the
\* actions it is split into, its symmetry, its temporal properties), the run notes it, and a behaviour
\* of states that were dropped, or that workers found, is not printed from a new search. With every
\* state kept it is printed from them, as 0.4.1 printed it.
EXTENDS Naturals, IOUtils
VARIABLES x
Init == x \in 0..5
Next == x < 10 /\ x' = x + 1
Spec == Init /\ [][Next]_x
Inv == x # 8
Prop == \E i \in {IOExec(<<"sh", "-c", "echo prep_ran >> side.log">>).exitValue} : <>(x = i)
====
