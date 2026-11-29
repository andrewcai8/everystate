---- MODULE CommandMidSearch ----
\* The search runs a command after the first states have been dropped: a new search to print the behaviour
\* would run it again, so the verdict and counts are printed without it, with a line on standard error
\* (CommandMidSearch.new.out). 0.4.1, which kept every state, printed the behaviour (CommandMidSearch.out).
EXTENDS Naturals, TLC, IOUtils
VARIABLES x
Init == x \in 0..3
Next == /\ x < 40
        /\ x' = x + 4
        /\ (x = 13 => IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0)
Inv == x # 37
====
