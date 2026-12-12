// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Reports tab (server settings, moderators): the reports members sent about
// a message or a member of this community, and "Mark resolved". Fluxer has no
// moderators' queue; Relay keeps one on the server. The bridge answers
// GET /guilds/{id}/relay-reports and POST /guilds/{id}/relay-reports/{report}/resolve
// (guild_admin routes, Reply::Reports). Evidence is only there when the
// reporter chose to share it; the server's copy of a message exists only in
// open communities, where the server can read messages.

import {SettingsSection} from '@app/features/app/components/dialogs/shared/SettingsSection';
import {SettingsTabContainer, SettingsTabContent} from '@app/features/app/components/dialogs/shared/SettingsTabLayout';
import {http} from '@app/features/platform/transport/RestTransport';
import {Button} from '@app/features/ui/button/Button';
import {WarningAlert} from '@app/features/ui/warning_alert/WarningAlert';
import type React from 'react';
import {useCallback, useEffect, useState} from 'react';

interface Person {
	id: string | null;
	username: string;
	global_name: string | null;
}

interface Report {
	id: string;
	reporter: Person;
	reported: Person;
	reason: string;
	evidence: string;
	message_copy: string;
	about_message: boolean;
	channel_name: string | null;
	created_at: string;
	resolved: boolean;
}

const name = (person: Person) => person.global_name || person.username;

function when(iso: string): string {
	const date = new Date(iso);
	return Number.isNaN(date.getTime()) ? iso : date.toLocaleString();
}

const card: React.CSSProperties = {
	display: 'flex',
	flexDirection: 'column',
	gap: 8,
	padding: '12px 14px',
	borderRadius: 8,
	background: 'var(--background-secondary, transparent)',
	border: '1px solid var(--background-modifier-accent, rgba(255,255,255,0.08))',
};
const muted: React.CSSProperties = {color: 'var(--text-secondary)', fontSize: '0.875rem', lineHeight: 1.4};
const quote: React.CSSProperties = {
	margin: 0,
	padding: '8px 10px',
	borderLeft: '3px solid var(--background-modifier-accent, rgba(255,255,255,0.2))',
	whiteSpace: 'pre-wrap',
	overflowWrap: 'anywhere',
	color: 'var(--text-primary)',
};

function ReportCard({report, busy, onResolve}: {report: Report; busy: boolean; onResolve: () => void}) {
	const where = report.about_message
		? report.channel_name
			? `About a message in #${report.channel_name}`
			: 'About a message'
		: 'About the member';
	return (
		<div style={card} data-flx="relay.guild-admin.report">
			<div style={{display: 'flex', justifyContent: 'space-between', gap: 12, alignItems: 'baseline'}}>
				<strong style={{color: 'var(--text-primary)'}}>{name(report.reported)}</strong>
				<span style={muted}>{when(report.created_at)}</span>
			</div>
			<span style={muted}>
				{where} · reported by {name(report.reporter)}
				{report.resolved ? ' · Resolved' : ''}
			</span>
			<p style={quote}>{report.reason}</p>
			{report.evidence && (
				<div>
					<span style={muted}>Shared by the reporter</span>
					<p style={quote}>{report.evidence}</p>
				</div>
			)}
			{report.message_copy && (
				<div>
					<span style={muted}>The server's copy of the message</span>
					<p style={quote}>{report.message_copy}</p>
				</div>
			)}
			{!report.resolved && (
				<div>
					<Button small variant="secondary" submitting={busy} onClick={onResolve}>
						Mark resolved
					</Button>
				</div>
			)}
		</div>
	);
}

export default function RelayReportsTab({guildId}: {guildId?: string}) {
	const [reports, setReports] = useState<Array<Report> | null>(null);
	const [error, setError] = useState<string | null>(null);
	const [busy, setBusy] = useState<string | null>(null);

	const load = useCallback(async () => {
		if (!guildId) return;
		setError(null);
		try {
			const response = await http.get<Array<Report>>(`/guilds/${guildId}/relay-reports`);
			setReports(response.body);
		} catch {
			setError('Reports could not be loaded. Try again.');
		}
	}, [guildId]);

	useEffect(() => {
		void load();
	}, [load]);

	const resolve = async (report: Report) => {
		setBusy(report.id);
		try {
			await http.post(`/guilds/${guildId}/relay-reports/${encodeURIComponent(report.id)}/resolve`);
			await load();
		} catch {
			setError('The report could not be marked resolved. Try again.');
		} finally {
			setBusy(null);
		}
	};

	const open = reports?.filter((r) => !r.resolved) ?? [];
	const done = reports?.filter((r) => r.resolved) ?? [];
	return (
		<SettingsTabContainer>
			<SettingsTabContent>
				{error && <WarningAlert title="Reports">{error}</WarningAlert>}
				<SettingsSection
					id="relay-reports-open"
					title="Reports"
					description="Reports members sent about a message or a member. Only what the reporter chose to share is here; in an end-to-end encrypted community the server cannot read messages."
					actions={
						<Button small variant="secondary" onClick={() => void load()}>
							Refresh
						</Button>
					}
				>
					<div style={{display: 'flex', flexDirection: 'column', gap: 10}}>
						{reports === null && !error && <span style={muted}>Loading reports…</span>}
						{reports !== null && open.length === 0 && <span style={muted}>No open reports.</span>}
						{open.map((report) => (
							<ReportCard
								key={report.id}
								report={report}
								busy={busy === report.id}
								onResolve={() => void resolve(report)}
							/>
						))}
					</div>
				</SettingsSection>
				{done.length > 0 && (
					<SettingsSection id="relay-reports-resolved" title="Resolved" isAdvanced defaultExpanded={false}>
						<div style={{display: 'flex', flexDirection: 'column', gap: 10}}>
							{done.map((report) => (
								<ReportCard key={report.id} report={report} busy={false} onResolve={() => {}} />
							))}
						</div>
					</SettingsSection>
				)}
			</SettingsTabContent>
		</SettingsTabContainer>
	);
}
