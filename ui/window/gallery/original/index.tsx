// SPDX-License-Identifier: AGPL-3.0-or-later
// The present window's own controls, each shown alone. The scenes stand in scenes/*.tsx.
import './open_stores';
import './runtime';
import {i18n} from '@lingui/core';
import {compileMessage} from '@lingui/message-utils/compileMessage';
import {I18nProvider} from '@lingui/react';
import {IconContext} from '@phosphor-icons/react';
import {createRoot, type Root} from 'react-dom/client';
import {flushSync} from 'react-dom';
import {scenes} from './scene';
import {running} from './runtime';
import british from 'british-texts';
import 'all-scenes';

running.put();

i18n.setMessagesCompiler(compileMessage);
i18n.loadAndActivate({locale: 'en-GB', messages: british});
let root: Root | undefined;
let logged: string[] = [];
(window as any).glog = (text: string) => logged.push(text);
(window as any).gallery = {
	names: () => [...scenes.keys()],
	take_log: () => logged.splice(0).join('\n'),
	clear: () => { root?.unmount(); root = undefined; },
	show: (name: string, element: Element) => {
		const Scene = scenes.get(name)!;
		root = createRoot(element);
		flushSync(() => root!.render(
			<I18nProvider i18n={i18n}>
				<IconContext.Provider value={{color: 'currentColor', weight: 'fill'}}><Scene /></IconContext.Provider>
			</I18nProvider>,
		));
	},
};
