---- MODULE ConstantCommand ----
\* A constant is the result of a command (CONSTANT C <- MakeC). A second search would run it again:
\* wherever the specification runs a command or writes a file (its constants, the actions it is split
\* into, its symmetry, its temporal properties), the run notes it, and a behaviour of states that were
\* dropped, or that workers found, is not printed from a new search. With every state kept it is printed
\* from them, as 0.4.1 printed it. Otherwise the verdict and counts are printed without it, with a line
\* on standard error (ConstantCommand.dropped.out).
EXTENDS Naturals, IOUtils
CONSTANT C
VARIABLES x
MakeC == IOExec(<<"sh", "-c", "echo const_ran >> side.log">>).exitValue
Init == x \in 0..5
Next == x < 10 /\ x' = x + 1 + C
Inv == x # 8
====
