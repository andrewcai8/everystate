---- MODULE SetEqSameWithoutBuilding ----
\* Sets TLC 1.7.4 compares with themselves without building them, which answers: Seq({1}) (and {S, S} of it),
\* SUBSET Nat (SubsetValue.equals compares the bases), Nat, and [Nat -> {1}] (SetOfFcnsValue.equals compares the
\* domains and the ranges).
EXTENDS Naturals, Sequences, FiniteSets
VARIABLE x
Init == x = 0
Next == x' = x
Inv == /\ LET S == Seq({1}) IN S = S /\ Cardinality({S, S}) = 1
       /\ LET S == SUBSET Nat IN S = S
       /\ LET S == Nat IN S = S
       /\ LET S == [Nat -> {1}] IN S = S
====
