---- MODULE SymmetryCommand ----
\* The symmetry set is computed by a command. A second search would run it again: wherever the
\* specification runs a command or writes a file (its constants, the actions it is split into, its
\* symmetry, its temporal properties), the run notes it, and a behaviour of states that were dropped, or
\* that workers found, is not printed from a new search. With every state kept it is printed from them,
\* as 0.4.1 printed it. Otherwise the verdict and counts are printed without it, with a line on standard
\* error (SymmetryCommand.dropped.out).
EXTENDS Naturals, TLC, IOUtils
CONSTANT P
VARIABLES x, p
Perms == IF IOExec(<<"sh", "-c", "echo sym_ran >> side.log">>).exitValue = 0 THEN Permutations(P) ELSE {}
Init == x \in 0..5 /\ p \in P
Next == x < 10 /\ x' = x + 1 /\ p' = p
Inv == x # 8
====
