// What differs between two runs of between.js: node between-diff.js <name> <other name> [prefix] [--all]
// Screens go through compare.js, person by person; then sounds, notifications, titles, requests and faults of each step.
const fs = require('fs'), path = require('path'), {spawnSync} = require('child_process');
const [A, B, only = ''] = process.argv.slice(2).filter(x => !x.startsWith('--')).map((x, i) => i < 2 ? path.join(__dirname, 'out/between', x) : x);
const a = JSON.parse(fs.readFileSync(A + '/events.json')), b = JSON.parse(fs.readFileSync(B + '/events.json'));
for (const n of Object.keys(a)) {
	if (!n.startsWith(only)) continue; if (!b[n]) { console.log('missing ' + n); continue; }
	if (a[n].err !== b[n].err) console.log(`${n}\n   - ${a[n].err || 'ok'}\n   + ${b[n].err || 'ok'}`);
	for (const pc of Object.keys(a[n]).filter(k => k !== 'err')) for (const k of ['title', 'heard', 'did', 'faults']) {
		const plain = v => v.replace('HttpError: ', '').replace(/ \([A-Z_]+\)$/, ''), x = [].concat(a[n][pc][k]).map(plain), y = [].concat((b[n][pc] || {})[k] || []).map(plain), gone = [...x], more = [];
		for (const v of y) { const i = gone.indexOf(v); if (i < 0) more.push(v); else gone.splice(i, 1); }
		if (gone.length + more.length) console.log(`${n} ${pc} ${k}\n${[...gone.map(v => '   - ' + v), ...more.map(v => '   + ' + v)].map(l => l.slice(0, 330)).join('\n')}`);
	}
}
for (const pc of fs.readdirSync(A, {withFileTypes: true}).filter(d => d.isDirectory()).map(d => d.name)) {
	console.log('\n== what ' + pc + ' sees'); const extra = process.argv.includes('--all') ? ['--all'] : process.argv.includes('--show') ? ['--show'] : [];
	console.log(spawnSync('node', [__dirname + '/compare.js', path.join(A, pc), path.join(B, pc), only, ...extra], {encoding: 'utf8', maxBuffer: 1 << 28}).stdout.split('\n').filter(l => !l.startsWith('1.0000')).join('\n'));
}
