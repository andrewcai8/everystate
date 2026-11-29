---
"everystate": patch
---

`[f EXCEPT ![k] = v]` fails, as TLC does, on a key outside the domain of a function whose domain holds tuples or sets. TLC keeps a function of several arguments, and one over a `SUBSET`, as a lazy value, and fails on an untyped model value, a tuple of another length or a set of sets used as a key against it, while a function over a literal set of the same elements or over `\X` leaves `f` unchanged; everystate holds one value for all of them, so it now refuses every such key (the user falls back to TLC). The parity grid gains functions over `SUBSET`, of two and three arguments and over `\X`, with keys of those shapes, and an application after the EXCEPT (6,037 more comparisons recorded from TLC 1.7.4); on the previous build 43 of them were answered where TLC fails, now none.
