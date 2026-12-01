// Set membership against TLC 1.7.4: `v \in S` for values of every kind (numbers, strings, sets, tuples,
// records, functions, untyped and typed model values) and sets of every kind (tuples, records,
// functions, sequences, SUBSET, intervals, filters, differences, intersections, unions and UNION of
// them), written inline, held in a state, and held in one of 1101 initial states so that the search
// writes it to disk and reads it back. Each cell must give TLC's verdict, which test/membership.tsv
// records (TRUE, FALSE, or ERR when TLC fails), held cells also with every state spilled (-frontier-mb 0)
// and with 3 workers, both of which serialize the states and read them back.
// A cell whose `expect` column differs from its `tlc` column is a known difference, and its note says why.
//
// usage: node test/membership.mjs [--bin path/to/everystate] [--jobs N] [--only regex]
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawn } from 'node:child_process';
const args = process.argv.slice(2);
const opt = (n, d) => { const i = args.indexOf(n); return i >= 0 ? args[i + 1] : d; };
const here = import.meta.dirname;
const bin = path.resolve(opt('--bin', process.env.EVERYSTATE_CMD ?? path.resolve(here, '../target/release/everystate')));
const jobs = Number(opt('--jobs', Math.min(4, Math.max(1, os.cpus().length >> 1))));
const only = opt('--only', '');

const VALUES = [
  ['int', '1'], ['bool', 'TRUE'], ['str', '"a"'], ['str2', '"ab"'], ['estr', '""'], ['eset', '{}'], ['set1', '{1}'],
  ['etup', '<<>>'], ['tup1', '<<1>>'], ['tup2', '<<1, 2>>'], ['tup2x', '<<1, "x">>'], ['tupa', '<<"a">>'], ['tup3', '<<1, 2, 3>>'],
  ['reca', '[a |-> 1]'], ['recb', '[b |-> 1]'], ['recab', '[a |-> 1, b |-> 2]'], ['recax', '[a |-> "x"]'],
  ['fcn1', '(1 :> 1)'], ['fcn0', '(0 :> 1)'], ['fcna', '("a" :> 1)'], ['fcnab', '("a" :> 1 @@ "b" :> 2)'], ['fcn12', '(1 :> 1 @@ 2 :> 2)'],
  ['mv', 'm1'], ['mvt', 'a_1'],
];
// [name, text, whether a state can hold it]
const SETS = [
  ['Cross', '({1} \\X {2})', 1], ['CrossEmptyL', '({} \\X {2})', 1], ['CrossEmptyR', '({1} \\X {})', 1], ['CrossStr', '(STRING \\X STRING)', 0],
  ['Cross3', '({1} \\X {2} \\X {3})', 1],
  ['RecSet', '[a : {1}]', 1], ['RecSetEmpty', '[a : {}]', 1], ['RecSet2', '[a : {1}, b : {2}]', 1], ['RecSetStr', '[a : STRING]', 0],
  ['Seq', 'Seq({1, 2})', 0], ['SeqEmpty', 'Seq({})', 0], ['SeqStr', 'Seq(STRING)', 0],
  ['FcnSet', '[{0} -> {1}]', 1], ['FcnSetStr', '[{"a"} -> {1}]', 1], ['FcnSetEmpty', '[{} -> {1}]', 1],
  ['Subset', '(SUBSET {0, 1})', 1], ['Interval', '(1..2)', 1], ['Filter', '{e \\in SUBSET {0, 1} : TRUE}', 1],
  ['FilterCross', '{e \\in ({1} \\X {2}) : TRUE}', 1],
  ['DiffSubset', '((SUBSET {0, 1}) \\ (SUBSET {0, 1}))', 1], ['DiffCross', '(({1} \\X {2}) \\ ({1} \\X {2}))', 1],
  ['DiffRec', '([a : {1}] \\ [a : {1}])', 1], ['DiffEmptyL', '({} \\ (SUBSET {0, 1}))', 1], ['DiffHitR', '({1} \\ (SUBSET {0, 1}))', 0],
  ['DiffHitCross', '(({1} \\X {2}) \\ [a : {1}])', 1], ['DiffSeq', '(Seq({1}) \\ {})', 0],
  ['CapSubsetEmpty', '((SUBSET {0, 1}) \\cap {})', 1], ['CapCrossEmpty', '(({1} \\X {2}) \\cap {})', 1], ['CapRecEmpty', '([a : {1}] \\cap {})', 1],
  ['CapEmptyCross', '({} \\cap ({1} \\X {2}))', 1], ['CapEmptySubset', '({} \\cap (SUBSET {0, 1}))', 1], ['CapCrossOne', '(({1} \\X {2}) \\cap {1})', 1],
  ['CapOneCross', '({1} \\cap ({1} \\X {2}))', 1], ['CapCrossCross', '(({1} \\X {2}) \\cap ({1} \\X {2}))', 1],
  ['CupCrossEmpty', '(({} \\X {0}) \\cup ({} \\X {1}))', 1], ['CupDiffEmpty', '(((SUBSET {0, 1}) \\ (SUBSET {0, 1})) \\cup {})', 1],
  ['CupEmptyCross', '({} \\cup ({1} \\X {2}))', 1], ['CupOneCross', '({1} \\cup ({1} \\X {2}))', 1], ['CupCrossOne', '(({1} \\X {2}) \\cup {1})', 1],
  ['CupSubsetEmpty', '((SUBSET {0, 1}) \\cup {})', 1],
  ['UnionCross', 'UNION {{} \\X {0}}', 1], ['UnionDiff', 'UNION {(SUBSET {0, 1}) \\ (SUBSET {0, 1})}', 1], ['UnionOneCross', 'UNION {{1}, {1} \\X {2}}', 1],
  ['UnionCrossOne', 'UNION {{1} \\X {2}, {1}}', 1],
];
function spec(st, vt, mode, mod) {
  const head = `---- MODULE ${mod} ----\nEXTENDS Naturals, Sequences, TLC\nCONSTANT m1, a_1\n`;
  const tla = mode === 'inline'
    ? `${head}VARIABLES x\nInit == x = 0\nNext == x = 0 /\\ x' = IF (${vt} \\in ${st}) THEN 1 ELSE 2\nInv == x # 1\n====\n`
    : mode === 'state'
      ? `${head}VARIABLES x, y\nInit == x = 0 /\\ y = ${st}\nNext == x = 0 /\\ x' = (IF (${vt} \\in y) THEN 1 ELSE 2) /\\ y' = y\nInv == x # 1\n====\n`
      : `${head}VARIABLES x, y\nInit == x \\in 0..1100 /\\ y = IF x = 1100 THEN ${st} ELSE {}\nNext == x = 1100 /\\ x' = (IF (${vt} \\in y) THEN 2001 ELSE 2002) /\\ y' = y\nInv == x # 2001\n====\n`;
  return { tla, cfg: 'CONSTANT m1 = m1\nCONSTANT a_1 = a_1\nINIT Init\nNEXT Next\nINVARIANT Inv\nCHECK_DEADLOCK FALSE\n' };
}
const verdict = out => out.includes('No error has been found') ? 'FALSE' : /^Error: Invariant Inv is violated/m.test(out) ? 'TRUE' : 'ERR';

const recorded = new Map();
for (const line of fs.readFileSync(path.join(here, 'membership.tsv'), 'utf8').split('\n').slice(1)) {
  if (!line.trim()) continue;
  const [id, tlc, expect, note] = line.split('\t');
  recorded.set(id, { tlc, expect, note });
}
const cells = [];
for (const [sn, st, held] of SETS) for (const [vn, vt] of VALUES) for (const mode of held ? ['inline', 'state', 'spill'] : ['inline']) {
  const id = `${sn}__${vn}__${mode}`;
  if (only && !new RegExp(only).test(id)) continue;
  if (!recorded.has(id)) throw new Error(`no recorded verdict for ${id}`);
  cells.push({ id, st, vt, mode });
}
const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'membership-test-'));
// with workers, a state held in one of 1101 initial states is serialized and read back by a worker
const par = { EVERYSTATE_PAR_MIN: '1', EVERYSTATE_PAR_CHUNK: '1' };
function run(cell, k, flags, env = {}) {
  const mod = `M${k}`, d = path.join(dir, mod);
  fs.mkdirSync(d, { recursive: true });
  const s = spec(cell.st, cell.vt, cell.mode, mod);
  fs.writeFileSync(path.join(d, `${mod}.tla`), s.tla);
  fs.writeFileSync(path.join(d, `${mod}.cfg`), s.cfg);
  return new Promise(resolve => {
    const p = spawn(bin, [...flags, '-config', `${mod}.cfg`, `${mod}.tla`], { cwd: d, env: { ...process.env, ...env, TMPDIR: d } });
    let out = '';
    p.stdout.on('data', x => { out += x; });
    p.stderr.on('data', x => { out += x; });
    const t = setTimeout(() => p.kill('SIGKILL'), 60000);
    p.on('close', () => { clearTimeout(t); resolve(verdict(out)); });
  });
}
const failed = [];
let next = 0;
await Promise.all(Array.from({ length: jobs }, async () => {
  while (next < cells.length) {
    const k = next++, c = cells[k], want = recorded.get(c.id).expect;
    const got = [await run(c, k, [])];
    if (c.mode !== 'inline') got.push(await run(c, k, ['-frontier-mb', '0']), await run(c, k, ['-workers', '3'], par));
    if (got.some(g => g !== want)) failed.push(`${c.id}: ${c.vt} \\in ${c.st} (${c.mode}) gives ${got.join(' / ')}, TLC ${recorded.get(c.id).tlc}${want !== recorded.get(c.id).tlc ? `, expected ${want}` : ''}`);
  }
}));
fs.rmSync(dir, { recursive: true, force: true });
const known = [...recorded.values()].filter(r => r.expect !== r.tlc).length;
for (const f of failed.sort()) console.log(`FAIL ${f}`);
console.log(`membership: ${cells.length - failed.length} of ${cells.length} cells as recorded (${known} known differences from TLC, each with its reason in test/membership.tsv) (bin: ${bin})`);
if (failed.length) process.exit(1);
