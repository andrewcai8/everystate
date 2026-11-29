---- MODULE ViewSymmetryConstraints ----
\* VIEW, SYMMETRY, CONSTRAINT, ACTION_CONSTRAINT, ALIAS and printing together, with a trace through
\* states that are no longer held.
EXTENDS Naturals, Sequences, TLC
CONSTANTS Nodes
VARIABLES cur, hist, step, extra
Sym == Permutations(Nodes)
Init ==
  /\ cur \in Nodes
  /\ hist = <<cur>>
  /\ step = 0
  /\ extra \in {0, 1}
  /\ PrintT(<<"init", extra>>)
ActA ==
  /\ step < 5
  /\ \E n \in Nodes :
      /\ cur' = n
      /\ hist' = Append(hist, n)
      /\ step' = step + 1
      /\ extra' \in {0, 1}
ActB ==
  /\ step < 5
  /\ cur' = cur
  /\ hist' = Append(hist, cur)
  /\ step' = step + 1
  /\ extra' = 2
Next == ActA \/ ActB
StateC == extra <= 1
ActC == PrintT(<<"ac", step>>) /\ (step = 0 => cur' # cur)
View == <<cur, step>>
Inv == step < 4
Alias == [c |-> cur, s |-> step, e |-> extra, next_s |-> step']
====
