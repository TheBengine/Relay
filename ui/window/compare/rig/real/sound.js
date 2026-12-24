// Microphones and loudspeakers that are not there: PulseAudio with four empty devices for each person. Every microphone
// speaks a text of its own, and what a loudspeaker got is compared with those texts by the loudness of every 20 ms.
const {spawn, execFileSync} = require('child_process'), fs = require('fs');
const RATE = 16000, STEP = RATE / 50, PEOPLE = ['alex', 'mira'], KEPT = 60 * RATE * 2;
exports.TEXTS = {
	'alex_mic1': ['en-us', 150, 'Good evening, this is the first microphone. I walked down to the harbour, and the boats were already leaving when the bell rang twice.'],
	'mira_mic1': ['en-gb+f3', 165, 'Hello there, Mira speaking. Yesterday we baked nine loaves of bread. Nobody ate them, so the birds had a wonderful feast in the garden.'],
	'alex_mic2': ['en-us+m7', 130, 'Second device now. Testing. Forty two. The train to the mountains leaves at six, and it does not wait.'],
	'mira_mic2': ['en-gb+f5', 140, 'Another headset. Listen. Rain fell on the old roof, slowly, then all at once, and we ran for the door laughing.'],
};
const loudness = b => { const n = Math.floor(b.length / 2 / STEP), out = new Float64Array(n); for (let i = 0; i < n; i++) { let s = 0; for (let k = 0; k < STEP; k++) { const v = b.readInt16LE((i * STEP + k) * 2) / 32768; s += v * v; } out[i] = Math.sqrt(s / STEP); } return out; };
const like = (a, b, at) => { // correlation of a with b from `at`, b going round
	const n = a.length; let ma = 0, mb = 0; for (let i = 0; i < n; i++) { ma += a[i]; mb += b[(i + at) % b.length]; } ma /= n; mb /= n;
	let x = 0, y = 0, z = 0; for (let i = 0; i < n; i++) { const p = a[i] - ma, q = b[(i + at) % b.length] - mb; x += p * q; y += p * p; z += q * q; }
	return y && z ? x / Math.sqrt(y * z) : 0;
};
exports.start = async folder => {
	fs.mkdirSync(folder + '/pulse', {recursive: true}); const env = {...process.env, PULSE_RUNTIME_PATH: folder + '/pulse', PULSE_SERVER: `unix:${folder}/sound`}, own = [], heard = {}, texts = {}, players = {};
	const run = (n, ...a) => { const c = spawn(n, a, {env, stdio: ['pipe', 'pipe', 'ignore']}); own.push(c); c.on('error', () => {}); c.stdin.on('error', () => {}); return c; };
	const sinks = PEOPLE.flatMap(p => ['mic1', 'mic2', 'spk1', 'spk2'].map(d => `${p}_${d}`));
	run('pulseaudio', '-n', '--daemonize=no', '--exit-idle-time=-1', '-L', `module-native-protocol-unix auth-anonymous=1 socket=${folder}/sound`, ...sinks.flatMap(s => ['-L', `module-null-sink sink_name=${s} rate=48000 channels=2`]));
	for (let i = 0; i < 50; i++) { try { execFileSync('pactl', ['info'], {env, stdio: 'ignore'}); break; } catch { await new Promise(r => setTimeout(r, 100)); } }
	for (const p of PEOPLE) { // what the person's Relay sees as sound devices
		const one = (name, kind, dev) => `pcm.${name} { type pulse device "${dev}" hint { show on description "${name}" } }\n`;
		fs.writeFileSync(`${folder}/${p}.conf`, `</usr/share/alsa/alsa.conf>\npcm.!default { type asym playback.pcm { type pulse device "${p}_spk1" } capture.pcm { type pulse device "${p}_mic1.monitor" } hint { show on description "Default" } }\n`
			+ one('Microphone1', 0, p + '_mic1.monitor') + one('Microphone2', 0, p + '_mic2.monitor') + one('Speakers1', 1, p + '_spk1') + one('Speakers2', 1, p + '_spk2'));
	}
	for (const [mic, [voice, speed, text]] of Object.entries(exports.TEXTS)) {
		execFileSync('espeak-ng', ['-v', voice, '-s', speed, '-w', `${folder}/${mic}.wav`, text]);
		const raw = execFileSync('ffmpeg', ['-v', 'error', '-i', `${folder}/${mic}.wav`, '-af', 'apad=pad_dur=0.8,volume=0.8', '-ar', RATE, '-ac', 1, '-f', 's16le', '-'], {maxBuffer: 1e8});
		texts[mic] = loudness(raw); const c = players[mic] = run('pacat', '--playback', '--device=' + mic, '--format=s16le', '--rate=' + RATE, '--channels=1', '--latency-msec=100');
		const feed = () => { while (c.exitCode === null && c.stdin.writable && c.stdin.write(raw)); }; c.stdin.on('drain', feed); feed();
	}
	for (const s of sinks) { // everything is written down, also what went into the microphones, to see how late it arrives
		heard[s] = {b: Buffer.alloc(KEPT), at: KEPT}; run('parec', '--device=' + s + '.monitor', '--format=s16le', '--rate=' + RATE, '--channels=1', '--latency-msec=20')
			.stdout.on('data', d => { const h = heard[s]; for (let i = 0; i < d.length;) { const n = Math.min(d.length - i, KEPT - h.at % KEPT); d.copy(h.b, h.at % KEPT, i, i + n); i += n; h.at += n; } });
	}
	const last = (s, seconds) => { const {b, at} = heard[s], end = (at & ~1) % KEPT, n = seconds * RATE * 2; return end >= n ? b.subarray(end - n, end) : Buffer.concat([b.subarray(KEPT - n + end), b.subarray(0, end)]); };
	return {
		// What came out of the loudspeaker in the last seconds: whose text, how alike (1 is the same) and how loud.
		heard(speaker, seconds = 5) {
			const a = loudness(last(speaker, seconds)), db = 20 * Math.log10(Math.sqrt(a.reduce((n, v) => n + v * v, 0) / (a.length || 1)) + 1e-9), found = [];
			for (const [mic, t] of Object.entries(texts)) { let best = 0; for (let at = 0; at < t.length; at++) best = Math.max(best, like(a, t, at)); found.push([mic, +best.toFixed(2)]); }
			found.sort((x, y) => y[1] - x[1]); return {db: Math.round(db), who: db < -65 ? 'silence' : found[0][1] > 0.6 ? found[0][0] : '?' + found[0].join(' '), like: found[0][1]};
		},
		// From the microphone to the other loudspeaker, in ms.
		late(mic, speaker, seconds = 8) {
			const fine = b => { const n = Math.floor(b.length / 160), out = new Float64Array(n); for (let i = 0; i < n; i++) { let s = 0; for (let k = 0; k < 80; k++) s += Math.abs(b.readInt16LE((i * 80 + k) * 2)); out[i] = s; } return out; };
			const a = fine(last(speaker, seconds - 1)), b = fine(last(mic, seconds)); let best = 0, at = 0;
			for (let lag = 0; lag < 200; lag++) { const part = b.subarray(b.length - a.length - lag, b.length - lag); if (part.length < a.length) break; const c = like(a, part, 0); if (c > best) { best = c; at = lag; } }
			return best > 0.6 ? at * 5 : null;
		},
		stop() { for (const c of own.reverse()) c.kill(); },
	};
};
