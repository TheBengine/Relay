import React from 'react'; import {createRoot} from 'react-dom/client'; import {flushSync} from 'react-dom';
import {LexicalComposerInput} from '@app/features/lexical/composer/LexicalComposerInput';
import {loadMarkdownParserWasm} from '@app/features/messaging/utils/markdown/parser/MarkdownParserWasm';
import {initializeEmojiParser} from '@app/features/messaging/utils/markdown/EmojiProviderSetup';
initializeEmojiParser();
const resolver: any = (name: string) => name === 'smile' ? {kind: 'standard', name, surrogate: '😄', url: null, display: ':smile:'} : name === 'troll' ? {kind: 'custom', emojiId: '99', animated: false, display: ':troll:', wire: '<:troll:99>'} : null;
const resolvers: any = {resolveUser: (q: string) => q.toLowerCase() === '@mira' ? {id: '7'} : null, resolveChannel: () => null, resolveRole: () => null};
// Suggestions as the composer around the field finds them, but from a list of three names.
const names = ['mira', 'mikkel', 'bob'];
const suggest = (handle: any) => { const slot = handle.getActiveSlotAutocompleteContext(); if (slot) return {slot: true, start: 0, end: 0, options: ['one', 'two'].filter(name => name.startsWith(slot.query))};
	const text = handle.getTextUpToCursor(), found = /(^|\s)([@:#][a-z]*)$/.exec(text); return found ? {slot: false, start: text.length - found[2].length, end: text.length, options: names.filter(name => name.startsWith(found[2].slice(1)))} : {slot: false, start: 0, end: 0, options: []}; };
const Field = ({suggests, handleRef, onChange, ...props}: any) => { const [now, set] = React.useState<any>({options: []}); const look = () => { const next = suggest(handleRef.current); set((old: any) => JSON.stringify(old) === JSON.stringify(next) ? old : next); };
	return <LexicalComposerInput {...props} handleRef={handleRef} onChange={(...a: any) => { onChange(...a); }} onCursorMove={() => { if (suggests && handleRef.current) look(); }} autocompleteOptions={now.options} autocompleteEnabled={now.options.length > 0} slotMenuActive={now.slot}
		onAutocompleteSelect={(name: any) => { w.log.push('select ' + name); if (now.slot) handleRef.current.applySlotChoice(name); else handleRef.current.replaceRange(now.start, now.end, {kind: 'text', text: name}, {leading: false, trailing: true}); }} />; };
let root: any; const w = window as any;
w.ready = loadMarkdownParserWasm();
w.mount = (options: any = {}) => { w.unmount(); const main = document.querySelector('main')!; root = createRoot(main); w.log = []; w.value = null; const ref = {current: null}; w.handle = ref;
  w.render = (more: any = {}) => { options = {...options, ...more}; flushSync(() => root.render(<Field placeholder="Message #general" disabled={false} handleRef={ref} specialMentionsAllowed autocompleteType="mention" autocompleteQuery="" autocompleteReferenceElement={null} autocompleteListboxId="list"
    onChange={(display, segments, wire) => { w.value = {display, segments, wire}; }} onEnter={() => { w.log.push('enter'); }} onArrowUp={() => { w.log.push('up'); return false; }} {...options} emojiShortcodeResolver={options.emojis ? resolver : undefined} slotResolvers={options.emojis ? resolvers : undefined} />)); }; w.render(); };
w.unmount = () => { root?.unmount(); root = null; };
