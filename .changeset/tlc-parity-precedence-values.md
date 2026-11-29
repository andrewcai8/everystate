---
'everystate': patch
---

Match TLC 1.7.4 where it accepted specs that everystate rejected. The parser now reads SUBSET, UNION and DOMAIN at SANY's precedence (10-13, not the book's 8 and 9) and reports a precedence conflict for any two infix operators whose ranges overlap unless they are one left-associative operator, so `{1} \cup UNION S \cup {4}` parses. A tuple compared with a string reads the string as its characters, a typed model value no longer fails an ordering, and a record compared with a nonempty tuple, or two functions of one size over different kinds of domain, fail the way TLC's `equals` does. The comparisons are pinned against TLC in `test/tlc-parity.test.ts`.
