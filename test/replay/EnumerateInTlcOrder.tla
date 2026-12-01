---- MODULE EnumerateInTlcOrder ----
\* Enumerations TLC 1.7.4 answers without evaluating all of a set's parts, measured with TLC's enumerators:
\* a product takes each factor's first element in turn and stops at one that has none (SetOfTuplesValue,
\* SetOfRcdsValue), SUBSET counts its base first and gives {{}} for an empty one without enumerating it
\* (SubsetValue.elementsNormalized), and a set of functions on an empty domain takes nothing from its range
\* (SetOfFcnsValue). ef6e0d8 enumerated every part: it failed on Nat, built SUBSET (1..25) or failed on
\* SUBSET (1..31) where TLC passes, and printed what no TLC enumeration evaluates.
EXTENDS Naturals, Sequences, FiniteSets, TLC
VARIABLE x
Init == x = 0
Next == x' = 0
ASSUME \A t \in {} \X Nat : FALSE
ASSUME \A t \in [{1} -> {}] \X Nat : FALSE
ASSUME \A t \in [a : {}, b : Nat] : FALSE
ASSUME \A t \in (SUBSET (1..25)) \X {} : FALSE
ASSUME \A t \in (SUBSET (1..31)) \X {} : FALSE
ASSUME \A t \in SUBSET [SUBSET (1..25) -> {}] : t = {}
ASSUME \A t \in {1} \X [{} -> [SUBSET (1..25) -> {1}]] : t = <<1, <<>>>>
ASSUME \A t \in [{} -> {a \in SUBSET {1} : PrintT("RANGE")}] : TRUE
ASSUME \A t \in {} \X {a \in SUBSET {1} : PrintT("AFTER")} : FALSE
ASSUME PrintT("DONE")
====
