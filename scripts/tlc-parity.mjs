// Records the verdicts of test/tlc-parity.test.ts from Java TLC, so the test needs no Java.
//
//   node scripts/tlc-parity.mjs --jar tla2tools.jar [--java java] [--only precedence|grouping|models|values]
//        [--workers 4] [--limit N] [--shard I/N] [--all] [--rejects]
//
// precedence.json maps an expression to what SANY does with `Test == <expression>`: "ok", or "conflict" when
// it stops with "Precedence conflict between ops". grouping.json maps an expression SANY accepts to the value
// TLC prints for it.
//
// models.json gives, for each model in models/, TLC's verdict (`tlc`: "ok <distinct states>", "invariant <name>
// trace <states in the trace>" or "error") beside what everystate must answer (`es`: "tlc" for the same
// verdict, "error" where it refuses what TLC 1.7.4 evaluates).
//
// values.json holds the module the test runs (`spec`, whose EXPR is the expression, and `cfg`), the value kinds
// (`values`), the expression shapes (`exprs`, A and B are the two operands; a shape in `setExprs` takes B only
// from `sets`) and the shapes of `baseExprs` (EXCEPT, function application: A is a function or another value
// out of `bases`, B ranges over every kind of `values` and of `baseValues`, kinds only these shapes use; a shape
// that has a C runs only on the bases of `applyAt`, which gives the argument C stands for, an element of the
// base's domain: a function of two arguments is applied to `1, "a"`) and, for each `shape|A|B` of that grid, what TLC prints for `PrintT(<<"R", shape>>)` or "error"
// (`tlc`). Only keys with no verdict yet are run unless --all is given. --rejects rewrites `esRejects`, the keys
// where TLC answers and everystate ($EVERYSTATE_BIN, else target/release/everystate) fails.
//
// The files are rewritten in place; --limit runs only the first N. --shard I/N (values only) runs the keys at
// positions I, I+N, ... of those to record, so N machines can each record a part into their own copy of values.json.
import { execFile } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { promisify } from 'node:util';

const exec = promisify(execFile);
const args = process.argv.slice(2);
const opt = (name, fallback) => {
  const at = args.indexOf(`--${name}`);
  return at < 0 ? fallback : args[at + 1];
};
const jar = opt('jar');
if (!jar) throw new Error('--jar tla2tools.jar is required');
const java = opt('java', 'java');
const only = opt('only');
const width = Number(opt('workers', '4'));
const limit = Number(opt('limit', '0'));
const root = path.resolve(import.meta.dirname, '..');
const fixtures = path.join(root, 'test/tlc-parity');
const scratch = fs.mkdtempSync(path.join(os.tmpdir(), 'tlc-parity-rec-'));

async function pool(jobs, fn) {
  const out = new Array(jobs.length);
  let next = 0;
  await Promise.all(
    Array.from({ length: width }, async (_, w) => {
      const dir = path.join(scratch, `w${w}`);
      fs.mkdirSync(dir, { recursive: true });
      while (next < jobs.length) {
        const i = next++;
        out[i] = await fn(jobs[i], dir);
      }
    }),
  );
  return out;
}

const run = (cmd, a, cwd) => exec(cmd, a, { cwd, maxBuffer: 1 << 26 }).then((r) => r.stdout + r.stderr, (e) => (e.stdout ?? '') + (e.stderr ?? ''));
let counter = 0;
// A JVM of its own per worker: TLC unpacks the standard modules into java.io.tmpdir, and parallel runs that
// share one directory read each other's half-written files.
const jvm = (dir) => ['-XX:+UseSerialGC', '-XX:TieredStopAtLevel=1', '-Xmx512m', `-Djava.io.tmpdir=${dir}`, '-cp', jar];

async function sany(expr, dir) {
  fs.writeFileSync(path.join(dir, 'P.tla'), `---- MODULE P ----\nEXTENDS Integers\nVARIABLE x\na == 1\nb == 2\nc == 3\nTest == ${expr}\n====\n`);
  const out = await run(java, [...jvm(dir), 'tla2sany.SANY', 'P.tla'], dir);
  if (/Precedence conflict/.test(out)) return 'conflict';
  if (/Fatal errors|Parse Error/.test(out)) throw new Error(`SANY failed on ${expr}:\n${out}`);
  return 'ok';
}

const expand = (fx, key) => {
  const [e, a, b] = key.split('|');
  const kinds = { ...fx.values, ...fx.baseValues };
  return (fx.exprs[e] ?? fx.baseExprs[e]).replace(/\b[ABC]\b/g, (t) => (t === 'C' ? fx.applyAt[a] : `(${kinds[t === 'A' ? a : b]})`));
};
const grid = (fx) => [
  ...Object.keys(fx.exprs).flatMap((e) =>
    Object.keys(fx.values).flatMap((a) => (fx.setExprs.includes(e) ? fx.sets : Object.keys(fx.values)).map((b) => `${e}|${a}|${b}`)),
  ),
  ...Object.keys(fx.baseExprs).flatMap((e) => (/\bC\b/.test(fx.baseExprs[e]) ? Object.keys(fx.applyAt) : fx.bases).flatMap((a) => [...Object.keys(fx.values), ...Object.keys(fx.baseValues)].map((b) => `${e}|${a}|${b}`))),
];

// What `PrintT` printed for the expression in values.json's module, or "error" when the assumption could not
// be evaluated.
async function verdict(cmd, pre, fx, expr, dir) {
  fs.writeFileSync(path.join(dir, 'Q.tla'), fx.spec.replace('EXPR', () => expr));
  fs.writeFileSync(path.join(dir, 'Q.cfg'), fx.cfg);
  const out = await run(cmd, [...pre, '-workers', '1', '-nowarning', '-deadlock', '-metadir', path.join(dir, `m${counter++}`), 'Q'], dir);
  const m = /^<<"R", (.*)>>$/m.exec(out);
  if (m) return m[1];
  if (/^Error: Evaluating assumption/m.test(out)) return 'error';
  throw new Error(`${cmd} gave no verdict for ${expr}:\n${out}`);
}
const valuesFile = path.join(fixtures, 'values.json');

const take = (keys) => (limit ? keys.slice(0, limit) : keys);

// A model run's outcome as models.json records it.
const outcome = (out) => {
  const states = /(\d+) distinct states found/.exec(out)?.[1];
  if (/No error has been found/.test(out)) return `ok ${states}`;
  const inv = /Invariant (\S+) is violated/.exec(out);
  if (inv) return `invariant ${inv[1]} trace ${(out.match(/^State \d+: /gm) ?? []).length}`;
  if (/Parsing or semantic analysis failed/.test(out)) return 'parse error';
  return /^Error:/m.test(out) ? 'error' : 'unknown';
};

if (!only || only === 'precedence') {
  const file = path.join(fixtures, 'precedence.json');
  const rec = JSON.parse(fs.readFileSync(file, 'utf8'));
  const keys = take(Object.keys(rec));
  const got = await pool(keys, sany);
  keys.forEach((k, i) => (rec[k] = got[i]));
  fs.writeFileSync(file, '{\n' + Object.entries(rec).map(([k, v]) => JSON.stringify(k) + ': ' + JSON.stringify(v)).join(',\n') + '\n}\n');
  console.log(`precedence: ${keys.length} expressions rechecked`);
}

if (!only || only === 'grouping') {
  const gfile = path.join(fixtures, 'grouping.json');
  const groups = JSON.parse(fs.readFileSync(gfile, 'utf8'));
  const fx = JSON.parse(fs.readFileSync(valuesFile, 'utf8'));
  const gkeys = Object.keys(groups);
  const printed = await pool(gkeys, (e, dir) => verdict(java, [...jvm(dir), 'tlc2.TLC'], fx, e, dir));
  gkeys.forEach((e, i) => (groups[e] = printed[i]));
  fs.writeFileSync(gfile, JSON.stringify(groups, null, 1) + '\n');
  console.log(`grouping: ${gkeys.length} values recorded`);
}

if (!only || only === 'models') {
  const file = path.join(fixtures, 'models.json');
  const models = JSON.parse(fs.readFileSync(file, 'utf8'));
  const dir = path.join(fixtures, 'models');
  const names = Object.keys(models);
  const got = await pool(names, (name, w) => run(java, [...jvm(w), 'tlc2.TLC', '-workers', '1', '-deadlock', '-metadir', path.join(w, `m${counter++}`), name], dir));
  names.forEach((name, i) => (models[name].tlc = outcome(got[i])));
  fs.writeFileSync(file, JSON.stringify(models, null, 1) + '\n');
  console.log(`models: ${names.length} verdicts recorded`);
}

if (!only || only === 'values') {
  const fx = JSON.parse(fs.readFileSync(valuesFile, 'utf8'));
  const all = grid(fx);
  const inGrid = new Set(all);
  for (const k of Object.keys(fx.tlc)) if (!inGrid.has(k)) delete fx.tlc[k];
  const [shard, shards] = opt('shard', '0/1').split('/').map(Number);
  const keys = take((args.includes('--all') ? all : all.filter((k) => !(k in fx.tlc))).filter((_, i) => i % shards === shard));
  const got = await pool(keys, (k, dir) => verdict(java, [...jvm(dir), 'tlc2.TLC'], fx, expand(fx, k), dir));
  keys.forEach((k, i) => (fx.tlc[k] = got[i]));
  console.log(`values: ${keys.length} comparisons recorded`);
  if (args.includes('--rejects')) {
    const es = process.env.EVERYSTATE_BIN ?? path.join(root, 'target/release/everystate');
    const answered = Object.keys(fx.tlc).filter((k) => fx.tlc[k] !== 'error');
    const mine = await pool(answered, (k, dir) => verdict(es, [], fx, expand(fx, k), dir));
    fx.esRejects = answered.filter((_, i) => mine[i] === 'error').sort();
    const wrong = answered.filter((k, i) => mine[i] !== 'error' && mine[i] !== fx.tlc[k]);
    if (wrong.length) console.log(`everystate answers differently from TLC: ${wrong.join(' ')}`);
    console.log(`values: ${fx.esRejects.length} comparisons TLC answers and everystate fails`);
  }
  const head = ['spec', 'cfg', 'values', 'exprs', 'sets', 'setExprs', 'baseValues', 'baseExprs', 'bases', 'applyAt'].map((k) => `${JSON.stringify(k)}: ${JSON.stringify(fx[k])}`);
  const tlc = Object.keys(fx.tlc).sort().map((k) => JSON.stringify(k) + ': ' + JSON.stringify(fx.tlc[k]));
  fs.writeFileSync(valuesFile, `{\n${head.join(',\n')},\n"tlc": {\n${tlc.join(',\n')}\n},\n"esRejects": [\n${fx.esRejects.map((k) => JSON.stringify(k)).join(',\n')}\n]\n}\n`);
}

fs.rmSync(scratch, { recursive: true, force: true });
