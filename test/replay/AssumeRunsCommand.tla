---- MODULE AssumeRunsCommand ----
EXTENDS Naturals, IOUtils
VARIABLE x
ASSUME IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0
Init == x = 0
Next == x < 3 /\ x' = x + 1
Inv == x < 3
====
