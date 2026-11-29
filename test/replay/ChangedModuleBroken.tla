---- MODULE ChangedModuleBroken ----
\* A module it extends (ChangedModuleBrokenDefs) is changed into a file that does not parse once the
\* search has printed its initial states, as an editor would while it runs. With every state kept (one
\* worker) the behaviour is printed from them, as 0.4.1 printed it. Otherwise the new search that would
\* print it cannot read the specification the search checked, so the verdict and counts are printed
\* without the behaviour, with a line on standard error (ChangedModuleBroken.dropped.out, .3w.out).
EXTENDS Naturals, ChangedModuleBrokenDefs
VARIABLES x, y
Init == x \in 0..Wide /\ y = 0
Next == y < 3 /\ y' = y + 1 /\ x' = x
Inv == ~(x = Wide /\ y = 3)
====
