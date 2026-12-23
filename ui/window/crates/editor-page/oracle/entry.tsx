import React from 'react'; import {createRoot} from 'react-dom/client'; import {flushSync} from 'react-dom';
import {LexicalComposerInput} from '@app/features/lexical/composer/LexicalComposerInput';
import {loadMarkdownParserWasm} from '@app/features/messaging/utils/markdown/parser/MarkdownParserWasm';
import {initializeEmojiParser} from '@app/features/messaging/utils/markdown/EmojiProviderSetup';
initializeEmojiParser();
const resolver: any = (name: string) => name === 'smile' ? {kind: 'standard', name, surrogate: '😄', url: null, display: ':smile:'} : name === 'troll' ? {kind: 'custom', emojiId: '99', animated: false, display: ':troll:', wire: '<:troll:99>'} : null;
const resolvers: any = {resolveUser: (q: string) => q.toLowerCase() === '@mira' ? {id: '7'} : null, resolveChannel: () => null, resolveRole: () => null};
let root: any; const w = window as any;
w.ready = loadMarkdownParserWasm();
w.mount = (options: any = {}) => { w.unmount(); const main = document.querySelector('main')!; root = createRoot(main); w.log = []; w.value = null; const ref = {current: null}; w.handle = ref;
  w.render = (more: any = {}) => { options = {...options, ...more}; flushSync(() => root.render(<LexicalComposerInput placeholder="Message #general" disabled={false} handleRef={ref} specialMentionsAllowed autocompleteOptions={[]} autocompleteType="mention" autocompleteQuery="" autocompleteEnabled={false} autocompleteReferenceElement={null} autocompleteListboxId="list"
    onChange={(display, segments, wire) => { w.value = {display, segments, wire}; }} onCursorMove={() => {}} onEnter={() => { w.log.push('enter'); }} onArrowUp={() => { w.log.push('up'); return false; }} {...options} emojiShortcodeResolver={options.emojis ? resolver : undefined} slotResolvers={options.emojis ? resolvers : undefined} />)); }; w.render(); };
w.unmount = () => { root?.unmount(); root = null; };
