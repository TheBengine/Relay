// The theme of the present window; src/look/theme.rs has the same functions.
import {fields} from '@app/features/user/state/SyncedField';
import AppStorage from '@app/features/platform/state/PersistentStorage';
import * as ThemeProfileCommands from '@app/features/theme/commands/ThemeProfileCommands';
import {noteLocale, noteText} from '@app/features/theme/fonts/ScriptFontLoader';
import {useCustomThemeStyle, useInstanceCustomCss} from '@app/features/theme/hooks/useCustomThemeStyle';
import {useHolidayClasses} from '@app/features/theme/hooks/useHolidayClasses';
import {useThemeCssVariables} from '@app/features/theme/hooks/useThemeCssVariables';
import AccountTheme from '@app/features/theme/state/AccountTheme';
import Theme from '@app/features/theme/state/Theme';
import ThemeLibrary from '@app/features/theme/state/ThemeLibrary';
import ThemeProfile from '@app/features/theme/state/ThemeProfile';
import {migrateThemeProfiles} from '@app/features/theme/state/ThemeProfileMigration';
import WindowsFont from '@app/features/theme/state/WindowsFont';
import {getActiveHolidaySlugs, millisecondsUntilNextLocalMidnight} from '@app/features/theme/utils/HolidayClassUtils';
import {getInstanceBrandVariables} from '@app/features/theme/utils/InstanceBrandColors';
import {findMissingThemeCssReferences, parseThemeMetadata, upsertThemeCssHeader} from '@app/features/theme/utils/ThemeCssUtils';
import {gateThemeCss, trustableSiteOf} from '@app/features/theme/utils/ThemeCssUrlGate';
import {THEME_DARK_DEFAULT_VARIABLE_VALUES as dark, THEME_LIGHT_DEFAULT_VARIABLE_VALUES as light, THEME_VARIABLES} from '@app/features/theme/variables/ThemeVariableManifest';
import {useThemeExists} from '@app/features/theme/hooks/useThemeExists';
import {useMemo, useState} from 'react';

void fields;
let lines: Array<string>;
let give: (options: Look) => void;
type Look = Record<string, any>;
export const LOOK: Look = {theme: 'dark', saturation: 1, underline: false, dim: true, select: false, font: 16, gutter: 16, spacing: 16, hdr: 'full', color: null,
	instanceCss: null, origins: null, enabledCss: null, css: null, media: 'https://media.example/x/', trusted: [], revision: 0};
const none: Array<never> = [];
const missing = (names: ReadonlyArray<string>) => void lines.push(`missing[${names.join()}]`);
const blocked = (url: string) => void lines.push(`blocked[${url}]`);
const rejected = (is: boolean) => void lines.push(`rejected[${is}]`);

export function ThemePage({into}: {into: Array<string>}) {
	lines = into;
	const [look, setLook] = useState(LOOK);
	give = setLook;
	useThemeCssVariables({effectiveTheme: look.theme, saturationFactor: look.saturation, alwaysUnderlineLinks: look.underline, dimStrikethroughText: look.dim,
		enableTextSelection: look.select, fontSize: look.font, messageGutter: look.gutter, messageGroupSpacing: look.spacing, hdrDisplayMode: look.hdr, instanceThemeColor: look.color});
	useInstanceCustomCss(look.instanceCss, look.origins);
	useCustomThemeStyle({enabledThemeCss: look.enabledCss, customThemeCss: look.css, themeLibraryAssets: none, themeLibraryLocalFiles: none, themeLibraryRevision: look.revision,
		mediaEndpoint: look.media, trustedSites: useMemo(() => look.trusted, [look.trusted.join()]), onMissingReferences: missing, onBlockedUrl: blocked, onCssRejected: rejected});
	useHolidayClasses();
	return <i>{look.theme}</i>;
}
export const look = (options: string) => give(JSON.parse(options));

export const gate = (css: string, media: string, objects: Array<string>, origins: Array<string>, trusted: Array<string>) => {
	const {css: out, rejected, blocked, blockedSites, keptMediaUrls} = gateThemeCss(css, {mediaEndpoint: media, objectUrls: new Set(objects), instanceOrigins: new Set(origins), trustedSites: new Set(trusted)});
	return JSON.stringify([out, rejected, blocked, blockedSites, keptMediaUrls]);
};
export const site = (value: string) => trustableSiteOf(value) ?? '';
export const brand = (color: string, theme: string, factor: number) => Object.values(getInstanceBrandVariables(color, theme, factor) ?? {}).join('|');
export const holidays = (at: number) => `${getActiveHolidaySlugs(new Date(at)).join()} ${millisecondsUntilNextLocalMidnight(new Date(at))}`;
export const css_tools = (css: string) => {
	const metadata = parseThemeMetadata(css, 'Fallback');
	const {name, description, author, version, tags} = metadata;
	return JSON.stringify([name, description, author, version, tags, upsertThemeCssHeader(css, metadata),
		findMissingThemeCssReferences(css, [], [], new Set()).map(({kind, reference, from, to}) => [kind === 'asset', reference, from, to])]);
};
export const fonts = (language: string, texts: Array<string>) => {
	(window as any).faces ??= [];
	document.documentElement.lang = language;
	if (language.startsWith('+')) noteLocale(language.slice(1));
	return texts.map((text) => (noteText(text), (window as any).faces.join())).join('|');
};

/** One thing done to the stores, and what they say then. */
export const themes = async (step: string) => {
	const {start, elsewhere, ...rest} = JSON.parse(step);
	const now = [];
	if (start === false) return JSON.stringify([Theme.effectiveTheme, ThemeProfile.isReady]);
	if (start) {
		await migrateThemeProfiles([]);
		await ThemeLibrary.init();
	}
	if ('server' in rest) AccountTheme.updateServerTheme(rest.server);
	if ('pick' in rest) ThemeProfileCommands.setThemePreference(rest.pick, 'account');
	if ('sync' in rest) ThemeProfileCommands.setSyncAcrossDevices(rest.sync);
	if ('css' in rest) ThemeProfileCommands.setCustomThemeCss(rest.css, 'account');
	if ('enable' in rest) await ThemeProfileCommands.setThemeEnabled(rest.enable, true, 'account');
	if ('disable' in rest) await ThemeProfileCommands.setThemeEnabled(rest.disable, false, 'account');
	if ('up' in rest) await ThemeProfileCommands.moveEnabledTheme(rest.up, -1, 'account');
	if ('remove' in rest) AppStorage.removeItem(rest.remove);
	if ('sans' in rest) WindowsFont.setUseFluxerSans(rest.sans);
	if ('add' in rest) await ThemeLibrary.importCssFiles([new File([rest.add], rest.file)]);
	if ('copy' in rest) await ThemeLibrary.duplicateTheme(rest.copy);
	if ('delete' in rest) await ThemeLibrary.deleteTheme(rest.delete);
	if ('rename' in rest) await ThemeLibrary.updateThemeDetails(rest.rename, {name: 'zz'});
	if ('backup' in rest) {
		await ThemeLibrary.uploadAssets([new File(['picture'], 'A.png', {type: 'image/png'})]);
		const text = JSON.stringify(await ThemeLibrary.buildExportPayload());
		now.push(text);
		await ThemeLibrary.resetLibrary();
		now.push(JSON.stringify(Object.values(await ThemeLibrary.importExportPayload(JSON.parse(text)))));
		now.push(ThemeLibrary.assets.map((asset) => `${asset.name} ${asset.mimeType} ${asset.size} ${asset.data?.size}`).join());
	}
	const themes = ThemeLibrary.themes.map((theme) => `${theme.name}/${theme.fileName}/${theme.source}`);
	return JSON.stringify([...now, Theme.effectiveTheme, ThemeProfile.themePreference, AccountTheme.syncAcrossDevices, ThemeProfile.customThemeCss,
		ThemeProfile.enabledThemeIds, ThemeProfile.activeThemeCss, themes, WindowsFont.nagbarDismissed]);
};

export const variables = () => JSON.stringify(THEME_VARIABLES.map((one) => [one.name, one.kind, one.groupId, one.groupLabel, one.source, dark[one.name], light[one.name]]));
const [server, nowhere] = [{mediaEndpoint: 'https://media.example/x/'}, {mediaEndpoint: ''}] as Array<any>;
export function ExistsPage() {
	const states = [useThemeExists('there', server), useThemeExists('gone', server)], none = useThemeExists('there', nowhere);
	return <i>{`[${states.join(', ')}] ${none}`}</i>;
}
