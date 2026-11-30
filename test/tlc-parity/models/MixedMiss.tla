---- MODULE MixedMiss ----
\* A phase in Bad is a bug that must be reported. Bad mixes strings and a tuple.
VARIABLE phase
Init == phase = "idle"
Next == UNCHANGED phase
Bad == {"x", "y", <<"q">>, "idle"}
NoBad == ~(phase \in Bad)
====
