---- MODULE LivenessViewSymmetry ----
\* A liveness property that holds, under VIEW and SYMMETRY.
EXTENDS Naturals, TLC
CONSTANTS Procs
VARIABLE turn, state, noise, pad
Sym == Permutations(Procs)
Init == turn \in Procs /\ state = [p \in Procs |-> "idle"] /\ noise = 0 /\ pad = [i \in 1..25 |-> i]
Try(p) == state[p] = "idle" /\ state' = [state EXCEPT ![p] = "wait"] /\ turn' = turn /\ noise' = (noise + 1) % 3 /\ pad' = pad
Enter(p) == state[p] = "wait" /\ turn = p /\ state' = [state EXCEPT ![p] = "crit"] /\ turn' = turn /\ noise' = (noise + 1) % 3 /\ pad' = pad
Exit(p) == state[p] = "crit" /\ state' = [state EXCEPT ![p] = "idle"] /\ turn' \in (Procs \ {p}) /\ noise' = (noise + 1) % 3 /\ pad' = pad
Next == \E p \in Procs : Try(p) \/ Enter(p) \/ Exit(p)
Spec == Init /\ [][Next]_<<turn, state, noise, pad>> /\ \A p \in Procs : WF_<<turn, state, noise, pad>>(Enter(p)) /\ WF_<<turn, state, noise, pad>>(Exit(p))
View == <<turn, state, pad>>
Liveness == \A p \in Procs : (state[p] = "wait") ~> (state[p] = "crit")
====
