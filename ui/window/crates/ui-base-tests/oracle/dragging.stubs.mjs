// What stands above panes and windows and has no part in what is compared.
import look from './look.stubs.mjs';
export default {
	...look,
	'@lingui/core/macro': `export const msg = text => text;`,
	'@lingui/react/macro': `export const useLingui = () => ({i18n: {_: text => text.message ?? text}});`,
};
