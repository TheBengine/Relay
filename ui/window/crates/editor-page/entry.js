// The same names on `window` as oracle/entry.tsx, over the Rust field.
import init, * as field from './editor_page.js';
const w = window; let shown = null, plain = false;
w.told = (name, value) => { name === 'log' ? w.log.push(value) : w[name] = value; };
w.ready = init();
w.chatInputSettings = {get renderComposerAsPlainText() { return plain; }, set renderComposerAsPlainText(on) { plain = on; if (shown) field.draw(shown, plain); }};
w.unmount = () => { if (shown) field.unmount(); shown = null; };
w.render = more => { shown = {...shown, ...more}; field.draw(shown, plain); };
w.mount = (options = {}) => { w.unmount(); w.log = []; w.value = null; shown = {...options}; field.draw(shown, plain); };
w.handle = {current: {focus: field.focus, getSelection: field.selection, getTextUpToCursor: field.text_up_to_cursor, getDisplayValue: field.display_value, replaceRange: field.replace_range,
	insertSlashCommand: field.insert_slash_command, wrapSelection: mark => field.wrap_selection(mark), hydrate: text => field.hydrate(text), clear: field.clear}};
