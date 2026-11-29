---- MODULE AliasEffectsWorkers ----
\* An ALIAS that prints and runs a command, evaluated once for each state of the behaviour printed, as
\* 0.4.1 evaluates it: whether the search kept the states, dropped them, or found the violation with
\* workers, nothing evaluates the ALIAS but the report that prints the behaviour.
EXTENDS Naturals, TLC, IOUtils
VARIABLES x
Init == x \in 0..5
Next == x < 10 /\ x' = x + 1
Inv == x # 8
Alias == [x |-> x, p |-> PrintT(<<"alias", x>>),
          r |-> IF x = 8 THEN IOExec(<<"sh", "-c", "echo alias_ran >> side.log">>).exitValue ELSE 0]
====
