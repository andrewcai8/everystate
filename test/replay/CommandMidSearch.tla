---- MODULE CommandMidSearch ----
\* The search runs a command. With every state dropped once expanded (-frontier-mb 0), a new search to
\* print the behaviour would run it again, so the verdict and counts are printed without it, with a line
\* on standard error (CommandMidSearch.dropped.out). Otherwise the few states are all kept, and the
\* behaviour is printed from them, as 0.4.1, which kept every state, printed it (CommandMidSearch.out).
EXTENDS Naturals, TLC, IOUtils
VARIABLES x
Init == x \in 0..3
Next == /\ x < 40
        /\ x' = x + 4
        /\ (x = 13 => IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0)
Inv == x # 37
====
