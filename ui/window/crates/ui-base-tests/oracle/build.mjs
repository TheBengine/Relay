// See scripts/oracle.sh. Class names come out as `File.module__name`, without the hash.
import {createRequire} from 'node:module'; import fs from 'node:fs'; import path from 'node:path';
const home = process.env.RW_HOME, area = process.argv[2], app = home + '/src/fluxer_app/src', packages = home + '/src/packages';
const {build} = createRequire(home + '/oracle/package.json')('esbuild');
const find = base => ['', '.tsx', '.ts', '/index.ts', '/index.tsx'].map(end => base + end).find(file => fs.existsSync(file) && fs.statSync(file).isFile());
/** `<area>.stubs.mjs` may answer other sources: `export default {'@app/x/Y': 'export default ...'}`. */
const stubsFile = path.resolve(`crates/ui-base-tests/oracle/${area}.stubs.mjs`), stubs = fs.existsSync(stubsFile) ? (await import(stubsFile)).default : {};
await build({
	entryPoints: [`crates/ui-base-tests/oracle/${area}.tsx`], outfile: `target/oracle/${area}.${process.pid}.js`, bundle: true, format: 'esm', target: 'es2022', jsx: 'automatic', logLevel: 'error',
	nodePaths: [home + '/oracle/node_modules', home + '/libs'], define: {'process.env.NODE_ENV': '"production"', 'import.meta.env': '{}'},
	plugins: [{name: 'source', setup(b) {
		b.onResolve({filter: /^@/}, ({path: name}) => {
			if (stubs[name]) return {path: name, namespace: 'stub'};
			if (!/^@(app|fluxer)\//.test(name)) return;
			if (name.endsWith('.module.css')) return {path: path.basename(name), namespace: 'classes'};
			const file = find(name.startsWith('@app/') ? app + name.slice(4) : packages + name.slice(7));
			return file ? {path: file} : {errors: [{text: `${name} is not there`}]};
		});
		b.onLoad({filter: /.*/, namespace: 'stub'}, ({path: name}) => ({contents: stubs[name], loader: 'tsx', resolveDir: app}));
		b.onLoad({filter: /.*/, namespace: 'classes'}, ({path: name}) => ({contents: `export default new Proxy({}, {get: (_, key) => '${name.replace(/\.css$/, '')}__' + String(key)})`}));
	}}],
});
// Several tests may build the same one at the same time.
fs.renameSync(`target/oracle/${area}.${process.pid}.js`, `target/oracle/${area}.js`);
