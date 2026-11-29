---
'everystate': patch
---

The parser reads SUBSET, UNION and DOMAIN at SANY's precedence (10-13, not the book's 8 and 9) and reports a precedence conflict for any two infix operators whose ranges overlap unless they are one left-associative operator, so `{1} \cup UNION S \cup {4}` parses. Comparisons of values of different kinds never answer where TLC fails: `{1} = Nat`, a record beside a nonempty tuple or function in a set, `Seq(S)`, `STRING`, `Nat` or an interval tested against a typed model value or a value of the wrong kind, and a tuple compared with a function over non-integers are errors, and records and functions compare field by field as TLC does. A string beside a tuple stays an error, as in TLC 1.8. The comparisons are pinned against TLC in `test/tlc-parity.test.ts`.
