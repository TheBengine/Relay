// Bundles oracle/dragging.tsx (react-dnd and parts of the present window, from $RW_HOME/src) into the folder of
// the test page. `run/dragging.mjs` calls it. Class names come out as `File.module__name`, without the hash.
import {createRequire} from 'node:module'; import {execFileSync} from 'node:child_process'; import fs from 'node:fs'; import path from 'node:path';
const home = process.env.RW_HOME ?? '/tmp/rw/kit', tools = home + '/oracle-dragging', app = home + '/src/fluxer_app/src', packages = home + '/src/packages';
if (!fs.existsSync(tools + '/node_modules/react-dnd-accessible-backend')) {
	fs.mkdirSync(tools, {recursive: true}); fs.writeFileSync(tools + '/package.json', '{"private": true}');
	execFileSync('npm', ['i', '--silent', '--no-fund', '--no-audit', 'esbuild', 'react@19.3.1', 'react-dom@19.3.1', 'react-dnd@16.0.1', 'dnd-core@16.0.1', 'react-dnd-html5-backend@16.0.1',
		'react-dnd-multi-backend@9.0.0', 'react-dnd-accessible-backend@2.1.0', 'mobx@7.1.8', 'mobx-react-lite@5.1.4', 'clsx'], {cwd: tools, stdio: 'inherit'});
}
const {build} = createRequire(tools + '/package.json')('esbuild');
const find = base => ['', '.tsx', '.ts', '/index.ts', '/index.tsx'].map(end => base + end).find(file => fs.existsSync(file) && fs.statSync(file).isFile());
const stubs = {
	'@app/features/platform/state/PersistentStorage': `export default {getItem: k => localStorage.getItem(k), setItem: (k, v) => localStorage.setItem(k, v), removeItem: k => localStorage.removeItem(k), subscribe: () => () => {}};`,
	'@app/features/platform/utils/AppLogger': `export class Logger { debug() {} info() {} warn() {} error(...a) { console.warn(...a); } }`,
	'@app/features/ui/focus_ring/FocusRing': `export default ({children}) => children;`,
	'@app/features/ui/focus_ring/FocusRingContext': `import {createContext} from 'react'; export default createContext({invalidate() {}});`,
	'@lingui/react/macro': `export const useLingui = () => ({i18n: {_: text => text}});`,
};
await build({
	entryPoints: [path.join(import.meta.dirname, 'dragging.tsx')], outfile: process.argv[2], bundle: true, format: 'esm', target: 'es2022', jsx: 'automatic', logLevel: 'error',
	nodePaths: [tools + '/node_modules'], define: {'process.env.NODE_ENV': '"production"', 'import.meta.env': '{}'},
	plugins: [{name: 'source', setup(b) {
		b.onResolve({filter: /^@(app|fluxer|lingui)\//}, ({path: name}) => {
			if (stubs[name]) return {path: name, namespace: 'stub'};
			if (name.endsWith('.module.css')) return {path: path.basename(name), namespace: 'classes'};
			const file = find(name.startsWith('@app/') ? app + name.slice(4) : packages + name.slice(7));
			return file ? {path: file} : {errors: [{text: `${name} is not there`}]};
		});
		b.onLoad({filter: /.*/, namespace: 'stub'}, ({path: name}) => ({contents: stubs[name], loader: 'tsx', resolveDir: app}));
		b.onLoad({filter: /.*/, namespace: 'classes'}, ({path: name}) => ({contents: `export default new Proxy({}, {get: (_, key) => '${name.replace(/\.css$/, '')}__' + String(key)})`}));
	}}],
});
