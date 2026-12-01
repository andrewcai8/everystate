---- MODULE ChangedJson ----
\* With -json, the specification is changed into a file that does not parse once the search has printed
\* START, as an editor would while it runs. The behaviour is printed from the states the search found, as
\* 0.4.1 printed it, in every mode: a line printed is an effect (18ba4ce), so the ASSUME keeps every state,
\* the archive or not. (ChangedRootBroken and the others print no line: without the archive, the new
\* search that would print their behaviour cannot read the specification the search checked.)
EXTENDS Naturals, TLC
ASSUME PrintT("START")
VARIABLES x, y
Init == x \in 0..20000 /\ y = 0
Next == y < 3 /\ y' = y + 1 /\ x' = x
Inv == ~(x = 20000 /\ y = 3)
====
