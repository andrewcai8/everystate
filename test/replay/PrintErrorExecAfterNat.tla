---- MODULE PrintErrorExecAfterNat ----
\* ToString of [Nat -> F] fails on Nat; F, whose predicate runs a command, is not evaluated (no side.log).
EXTENDS Naturals, TLC, IOUtils
ASSUME PrintT(<<">>", ToString([Nat -> {x \in SUBSET {1} : IOExec(<<"sh", "-c", "echo ran >> side.log">>).exitValue = 0}])>>)
VARIABLE x
Init == x = 0
Next == x' = x
====
