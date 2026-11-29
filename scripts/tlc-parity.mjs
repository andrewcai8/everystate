// Records the verdicts of test/tlc-parity.test.ts from Java TLC, so the test needs no Java.
//
//   node scripts/tlc-parity.mjs --jar tla2tools.jar [--java java] [--only precedence|values] [--workers 4]
//        [--limit N] [--accepts]
//
// precedence.json maps an expression to what SANY does with `Test == <expression>`: "ok", or "conflict" when
// it stops with "Precedence conflict between ops". values.json holds the value kinds (`values`), the
// expression shapes (`exprs`, A and B are the two operands) and, for each `shape|A|B`, what TLC prints for
// `ASSUME PrintT(<<"R", shape>>)` or "error". --accepts rewrites `esAccepts`, the keys where TLC fails and
// target/release/everystate answers. The files are rewritten in place; --limit rechecks only the first N.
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

async function sany(expr, dir) {
  fs.writeFileSync(path.join(dir, 'P.tla'), `---- MODULE P ----\nEXTENDS Integers\nVARIABLE x\na == 1\nb == 2\nc == 3\nTest == ${expr}\n====\n`);
  const out = await run(java, ['-cp', jar, 'tla2sany.SANY', 'P.tla'], dir);
  if (/Precedence conflict/.test(out)) return 'conflict';
  if (/Fatal errors|Parse Error/.test(out)) throw new Error(`SANY failed on ${expr}:\n${out}`);
  return 'ok';
}

const spec = (expr) =>
  `---- MODULE Q ----\nEXTENDS Naturals, FiniteSets, TLC\nCONSTANTS m, mt, mt2\nVARIABLE x\nASSUME PrintT(<<"R", ${expr}>>)\nInit == x = 0\nNext == UNCHANGED x\n====\n`;
const CFG = 'INIT Init\nNEXT Next\nCONSTANTS m = m\n mt = a_x\n mt2 = b_y\n';
const expand = (fx, key) => {
  const [e, a, b] = key.split('|');
  return fx.exprs[e].replaceAll('A', `(${fx.values[a]})`).replaceAll('B', `(${fx.values[b]})`);
};

async function tlc(fx, key, dir) {
  fs.writeFileSync(path.join(dir, 'Q.tla'), spec(expand(fx, key)));
  fs.writeFileSync(path.join(dir, 'Q.cfg'), CFG);
  const out = await run(java, ['-cp', jar, 'tlc2.TLC', '-workers', '1', '-nowarning', '-deadlock', '-metadir', path.join(dir, `m${counter++}`), 'Q'], dir);
  const m = /^<<"R", (.*)>>$/m.exec(out);
  if (m) return m[1];
  if (/^Error: Evaluating assumption/m.test(out)) return 'error';
  throw new Error(`TLC gave no verdict for ${key}:\n${out}`);
}

async function es(fx, key, dir) {
  const bin = path.join(root, 'target/release/everystate');
  fs.writeFileSync(path.join(dir, 'Q.tla'), spec(expand(fx, key)));
  fs.writeFileSync(path.join(dir, 'Q.cfg'), CFG);
  const out = await run(bin, ['-workers', '1', '-nowarning', '-deadlock', '-metadir', path.join(dir, `m${counter++}`), 'Q'], dir);
  return /^<<"R", (.*)>>$/m.test(out);
}

const take = (keys) => (limit ? keys.slice(0, limit) : keys);

if (only !== 'values') {
  const file = path.join(fixtures, 'precedence.json');
  const rec = JSON.parse(fs.readFileSync(file, 'utf8'));
  const keys = take(Object.keys(rec));
  const got = await pool(keys, sany);
  keys.forEach((k, i) => (rec[k] = got[i]));
  fs.writeFileSync(file, '{\n' + Object.entries(rec).map(([k, v]) => JSON.stringify(k) + ': ' + JSON.stringify(v)).join(',\n') + '\n}\n');
  console.log(`precedence: ${keys.length} expressions rechecked`);
}

if (only !== 'precedence') {
  const file = path.join(fixtures, 'values.json');
  const fx = JSON.parse(fs.readFileSync(file, 'utf8'));
  const keys = take(Object.keys(fx.tlc));
  const got = await pool(keys, (k, dir) => tlc(fx, k, dir));
  keys.forEach((k, i) => (fx.tlc[k] = got[i]));
  if (args.includes('--accepts')) {
    const rejected = Object.keys(fx.tlc).filter((k) => fx.tlc[k] === 'error');
    const answers = await pool(rejected, (k, dir) => es(fx, k, dir));
    fx.esAccepts = rejected.filter((_, i) => answers[i]);
  }
  const body = `{\n"values": ${JSON.stringify(fx.values)},\n"exprs": ${JSON.stringify(fx.exprs)},\n"tlc": {\n${Object.keys(fx.tlc)
    .sort()
    .map((k) => JSON.stringify(k) + ': ' + JSON.stringify(fx.tlc[k]))
    .join(',\n')}\n},\n"esAccepts": [\n${fx.esAccepts.map((k) => JSON.stringify(k)).join(',\n')}\n]\n}\n`;
  fs.writeFileSync(file, body);
  console.log(`values: ${keys.length} comparisons rechecked`);
}

fs.rmSync(scratch, { recursive: true, force: true });
