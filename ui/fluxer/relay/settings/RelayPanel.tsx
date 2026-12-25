// SPDX-License-Identifier: AGPL-3.0-or-later
//
// One Relay panel (see state/FlowTypes.ts PanelView): the content of a
// Relay-only settings tab that Rust describes, because it depends on many
// states the egui pages already handle (hosting, co-hosts, Discord sharing,
// account, updates, help ...). Drawn only with Fluxer's SettingsSection,
// buttons and fields. Registered tabs: settings/RelaySettingsTabs.ts.

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {SettingsTabContainer, SettingsTabContent} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import SelectedGuild from '@app/features/navigation/state/SelectedGuild';
import {Button} from '@app/features/ui/button/Button';
import * as ModalCommands from '@app/features/ui/commands/ModalCommands';
import {modal} from '@app/features/ui/commands/ModalCommands';
import * as UnsavedChangesCommands from '@app/features/ui/commands/UnsavedChangesCommands';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import {Trans} from '@lingui/react/macro';
import {createElement, useCallback, useEffect, useState} from 'react';
import {Block, Field} from '../components/RelayBlocks';
import {FieldError} from '../components/RelayControls';
import styles from '../components/RelaySettings.module.css';
import {RelayError, RelayHost} from '../host/RelayHost';
import type {RelayPanel as PanelId} from '../host/methods';
import {TypedConfirmModal} from '../modals/TypedConfirmModal';
import {RelayScreens} from '../screens';
import type {FlowAction, PanelView} from '../state/FlowTypes';

interface Props {
	panel: PanelId;
	/** The community a server-settings panel is about (Fluxer guild snowflake). */
	guildId?: string;
	/** Fluxer tab id, for the unsaved-changes banner. */
	tabId: string;
}

export function RelayPanel({panel, guildId, tabId}: Props) {
	const [view, setView] = useState<PanelView | null>(null);
	const [error, setError] = useState<RelayError | null>(null);
	const [pending, setPending] = useState<string | null>(null);
	const scope = {panel, guild_id: guildId ?? null};

	const reload = useCallback(() => {
		// Settings that name no community are about the one on screen.
		RelayHost.call<PanelView>('panel.get', {panel, guild_id: guildId ?? null, on_screen: SelectedGuild.selectedGuildId})
			.then(setView)
			.catch(setError);
	}, [panel, guildId]);

	useEffect(() => {
		reload();
		return RelayHost.subscribe('panel', (value) => {
			const event = value as {panel: string; guild_id?: string | null; view: PanelView};
			if (event.panel === panel && (event.guild_id ?? null) === (guildId ?? null)) setView(event.view);
		});
	}, [reload, panel, guildId]);

	const act = async (action: FlowAction, row?: string, typed?: string) => {
		setPending(action.id);
		setError(null);
		try {
			await RelayHost.call('panel.action', {...scope, action: action.id, row: row ?? null, typed: typed ?? null});
		} catch (error) {
			setError(error as RelayError);
		} finally {
			setPending(null);
		}
	};

	useEffect(() => {
		UnsavedChangesCommands.setUnsavedChanges(tabId, Boolean(view?.dirty));
		UnsavedChangesCommands.setTabData(tabId, {
			onSave: () => void act({id: 'save', label: '', variant: 'primary', enabled: true}).catch(setError),
			onReset: () => void act({id: 'discard', label: '', variant: 'secondary', enabled: true}).catch(setError),
			isSubmitting: pending === 'save',
		});
		return () => UnsavedChangesCommands.clearUnsavedChanges(tabId);
	}, [view?.dirty, pending, tabId]);

	const press = (action: FlowAction, row?: string) => {
		if (action.opens_flow) {
			void RelayScreens.openFlow(action.opens_flow.kind, {...action.opens_flow.params, guild_id: guildId ?? null});
			return;
		}
		if (action.opens_tab) {
			void RelayScreens.openUserSettings(action.opens_tab);
			return;
		}
		if (action.confirm) {
			const {title, body, label, typed} = action.confirm;
			ModalCommands.push(
				modal(() =>
					createElement(TypedConfirmModal, {
						title,
						body,
						expected: typed ?? null,
						prompt: typed ? `Type ${typed} to confirm.` : undefined,
						confirmLabel: label,
						run: (text: string) => act(action, row, text),
					}),
				),
			);
			return;
		}
		void act(action, row).catch(setError);
	};

	const input = (field: string, value: string | boolean | number) => {
		void RelayHost.call('panel.input', {...scope, field, value}).catch(setError);
	};

	const button = (action: FlowAction, row?: string) => (
		<Button
			key={action.id}
			small
			variant={action.variant}
			disabled={!action.enabled || pending !== null}
			submitting={pending === action.id || action.busy}
			onClick={() => press(action, row)}
			data-flx={`relay.panel.${panel}.${action.id}`}
		>
			{action.label}
		</Button>
	);

	if (!RelayHost.connected) {
		return (
			<SettingsTabContainer>
				<WarningAlert title={<Trans>Not available</Trans>}>
					<Trans>This window is not connected to Relay.</Trans>
				</WarningAlert>
			</SettingsTabContainer>
		);
	}
	return (
		<SettingsTabContainer data-flx={`relay.panel.${panel}`}>
			<SettingsTabContent>
				{view?.notice && <WarningAlert title={view.notice.title}>{view.notice.text}</WarningAlert>}
				{view?.sections.map((section) => (
					<SettingsSection
						key={section.id}
						id={section.id}
						title={section.title}
						description={section.description ?? undefined}
						isAdvanced={section.advanced}
						defaultExpanded={!section.advanced}
					>
						<div className={styles.stack}>
							{section.blocks.map((block, index) => (
								<Block key={`${index}-${block.kind}`} block={block} />
							))}
							{section.fields.map((field) => (
								<Field key={field.id} field={field} onInput={input} />
							))}
							{section.rows && section.rows.length > 0 && (
								<div className={styles.list}>
									{section.rows.map((row) => (
										<div key={row.id} className={styles.listRow}>
											<div className={styles.listRowMain}>
												<span className={styles.listRowTitle}>{row.title}</span>
												{row.meta && <span className={styles.listRowMeta}>{row.meta}</span>}
											</div>
											{row.badge && (
												<span
													className={
														row.badge.tone === 'good'
															? styles.badgeGood
															: row.badge.tone === 'bad'
																? styles.fieldError
																: styles.listRowMeta
													}
												>
													{row.badge.text}
												</span>
											)}
											{row.actions.map((action) => button(action, row.id))}
										</div>
									))}
								</div>
							)}
							{section.actions.length > 0 && <div className={styles.row}>{section.actions.map((a) => panel === 'updates' && a.id.startsWith('restart_') ? null : button(a))}</div>}
						</div>
					</SettingsSection>
				))}
				<FieldError error={error} />
			</SettingsTabContent>
		</SettingsTabContainer>
	);
}
