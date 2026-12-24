// Compares two folders of saved screens (reference and candidate), screen by screen.
//   node compare.js <reference> <candidate> [prefix] [--pictures]  [--show: the first differences, --all: every one]
// DOM: both pages become one line per tag/text; ids, times and other values that change on every start are masked.
// Prints: share of equal lines (1 = same), number of lines only here/only there, and the first differences.
const fs = require('fs'), path = require('path'), {execFileSync, spawnSync} = require('child_process'), os = require('os');
const [A, B, only = ''] = process.argv.slice(2).filter(x => !x.startsWith('--')), pics = process.argv.includes('--pictures');
const names = []; const walk = (d, b = '') => { for (const e of fs.readdirSync(d, {withFileTypes: true})) e.isDirectory() ? walk(d + '/' + e.name, b + e.name + '/') : e.name.endsWith('.html') && names.push(b + e.name.slice(0, -5)); }; walk(A);
// Again until nothing is left: what stands around a removed piece can be such a piece itself.
const without = (text, piece) => { for (let before; before !== text;) { before = text; text = text.replace(piece, ''); } return text; };
const lines = f => without(fs.readFileSync(f, 'utf8').replace(/<head[\s\S]*?<\/head>/i, ''), /<(script|style|noscript)\b[\s\S]*?<\/\1>/gi)
	.replace(/(github\.io\/Relay\/#)v=[^") ]*/g, '$1INVITATION').replace(/<div[^>]*id="fluxer-boot-end"[^>]*><\/div>/g, '')
	// The picture of somebody without one follows from their id, and ids are new on every start.
	.replace(/<img[^>]*data-flx="ui\.base-avatar\.image"[^>]*>/g, m => m.replace(/src="\/assets\/[0-9a-f]+\.png"/, 'src="DEFAULT"'))
	.replace(/<image[^>]*data-flx="app\.group-dm-avatar\.image[^"]*"[^>]*>/g, m => m.replace(/href="\/assets\/[0-9a-f]+\.png"/, 'href="DEFAULT"'))
	.replace(/<div[^>]*data-flx="app\.group-dm-avatar\.default-icon-container"[^>]*>/g, m => m.replace(/background-color: rgb\([^)]*\)/, 'background-color: DEFAULT'))
	// Empty places the present window keeps for a call and for suggestions; ours makes them when there is something in them.
	.replace(/<div[^>]*data-incoming-call-portal="true"[^>]*><\/div>/g, '').replace(/<div aria-hidden="true"[^>]*>(<div[^>]*>)?<div[^>]*aria-label="Typeahead menu"[^>]*><\/div>(<\/div>)?<\/div>/g, '')
	// What the present window fetches ahead, and the names two libraries make for the same thing.
	.replace(/<link\b[^>]*rel="preload"[^>]*>/g, '')
	.replace(/_r_[0-9a-z]+_/g, '_r_').replace(/ style=\"\"/g, '').replace(/«r[0-9a-z]+»/g, '_r_').replace(/react-aria[-:\w]*/g, 'react-aria').replace(/\b(base-ui|floating-ui|radix)-[\w:-]*/g, '$1').replace(/ id="base-ui"/g, ' id="_r_"').replace(/:r[0-9a-z]+:/g, '_r_')
	.replace(/[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/g, 'UUID').replace(/\b[0-9a-f]{32,64}\b/g, 'HASH').replace(/\b\d{15,20}\b/g, 'ID')
	.replace(/(aria-controls|data-popout-key|aria-owns|\bid)="\d+"/g, '$1="N"').replace(/<rect[^>]*data-flx="ui\.base-avatar\.skeleton"[^>]*>(<\/rect>)?/g, '')
	.replace(/https?:\/\/127\.0\.0\.1:\d+/g, 'HOST').replace(/blob:[^"'\s)]+/g, 'BLOB')
	.replace(/\b\d{4}-\d{2}-\d{2}T[\d.:]+Z?/g, 'TIMESTAMP').replace(/>\d{1,2}(s|m|h)</g, '>AGO<')
	.replace(/\b\d{1,2}:\d{2}(:\d{2})?\b/g, 'TIME').replace(/\b\d{4}-\d{2}-\d{2}T[\d.:]+Z?/g, 'TIMESTAMP').replace(/\b\d{1,2}\/\d{1,2}\/\d{4}\b/g, 'DATE').replace(/\b(Mon|Tues|Wednes|Thurs|Fri|Satur|Sun)day,? \d{1,2} \w+ \d{4}\b/g, 'DATE')
	.replace(/\b\d+(\.\d+)? ?ms\b/g, 'MS').replace(/(-?\d+\.\d{2})\d+/g, '$1')
	.replace(/></g, '>\n<').replace(/>([^<\n]+)</g, '>\n$1\n<')
	.split('\n').map(l => l.startsWith('<') && !l.startsWith('</') ? l.replace(/^<([\w-]+)([\s\S]*?)(\/?)>$/, (m, t, a) => '<' + t + [...a.matchAll(/([^\s=]+)(?:="([^"]*)")?/g)].map(x => ' ' + x[1] + (x[2] === undefined ? '' : `="${x[1] === 'class' ? x[2].trim().split(/\s+/).sort().join(' ') : x[2]}"`)).sort().join('') + '>') : l.trim()).filter(Boolean);
const tmp = fs.mkdtempSync(os.tmpdir() + '/cmp'); let sum = 0, n = 0, same = 0; const out = [];
for (const s of names.sort()) {
	if (!s.startsWith(only)) continue; const g = path.join(B, s + '.html'); if (!fs.existsSync(g)) { console.log('missing ' + s); continue; }
	const a = lines(path.join(A, s + '.html')), b = lines(g); fs.writeFileSync(tmp + '/a', a.join('\n')); fs.writeFileSync(tmp + '/b', b.join('\n'));
	const d = spawnSync('diff', ['-U0', tmp + '/a', tmp + '/b'], {encoding: 'utf8', maxBuffer: 1 << 28}).stdout.split('\n').slice(2).filter(l => /^[-+]/.test(l));
	const share = 1 - d.length / (a.length + b.length); sum += share; n++; if (!d.length) same++;
	out.push({s, share, minus: d.filter(l => l[0] === '-').length, plus: d.filter(l => l[0] === '+').length, first: process.argv.includes('--all') ? d : d.slice(0, 4).map(l => l.slice(0, 200)), d});
}
for (const o of out.sort((x, y) => x.share - y.share)) { console.log(`${o.share.toFixed(4)} ${o.s} -${o.minus} +${o.plus}`); if (o.share < 1 && (process.argv.includes('--show') || process.argv.includes('--all'))) console.log('   ' + o.first.join('\n   ')); }
console.log(`${same} of ${n} screens equal, mean share ${(sum / n).toFixed(4)}`); fs.rmSync(tmp, {recursive: true});
if (process.argv.includes('--show')) { // The differences that recur, so that one repair can settle many screens.
	const seen = new Map(); for (const o of out) for (const l of new Set(o.d)) if (!/^[-+]<\/\w/.test(l)) seen.set(l, [...(seen.get(l) || []), o.s]);
	console.log('\nDifferences by number of screens:');
	for (const [l, screens] of [...seen].sort((x, y) => y[1].length - x[1].length).slice(0, 60)) console.log(`${screens.length} ${l.slice(0, 260)}  (${screens[0]})`);
}
if (pics) console.log(execFileSync('python3', ['-I', __dirname + '/pixels.py', A, B, only], {encoding: 'utf8'}));
