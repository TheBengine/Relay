// SPDX-License-Identifier: AGPL-3.0-or-later
// Relay: a livekit-client engine for Relay calls.
//
// Fluxer's call view only sees a livekit-client `Room`. Fluxer itself runs
// peer-to-peer calls by giving that Room its own engine
// (`features/voice/engine/mesh/VoiceMeshEngine.ts`); Relay does the same.
// This engine never opens a peer connection and never touches audio: Relay's
// voice runs in Rust. It builds the participants from Fluxer's own voice
// states, shows video that Rust decoded (RelayFrameTracks), and reports who
// is speaking from Rust's voice activity.

import {
	type AddTrackRequest,
	Codec,
	EngineEvent,
	type InternalRoomOptions,
	JoinResponse,
	type LocalParticipant,
	type LocalTrack,
	LocalTrackPublication,
	LocalVideoTrack,
	ParticipantEvent,
	ParticipantInfo,
	ParticipantInfo_State,
	ParticipantPermission,
	type PCTransportManager,
	PCTransportState,
	type RemoteParticipant,
	type Room,
	RTCEngine,
	SignalClient,
	SignalConnectionState,
	type SignalOptions,
	SpeakerInfo,
	Track,
	TrackInfo,
	type TrackPublishOptions,
} from 'livekit-client';
import type {RelayHostLike} from './RelayHostLike';
import type {RelayLocalState} from './RelayLocalParticipant';

export const RELAY_VOICE_TOKEN = 'relay';
export const RELAY_VOICE_ENDPOINT = 'wss://relay.invalid';

export type RelaySource = 'microphone' | 'camera' | 'screen_share';
const SOURCES: ReadonlyArray<RelaySource> = ['microphone', 'camera', 'screen_share'];
const TRACK_SOURCE: Readonly<Record<RelaySource, Track.Source>> = {
	microphone: Track.Source.Microphone,
	camera: Track.Source.Camera,
	screen_share: Track.Source.ScreenShare,
};
const TRACK_KIND: Readonly<Record<RelaySource, Track.Kind>> = {
	microphone: Track.Kind.Audio,
	camera: Track.Kind.Video,
	screen_share: Track.Kind.Video,
};

export interface RelayVoiceTarget {
	guildId: string | null;
	channelId: string;
	connectionId: string;
	userId: string;
}

/** One voice state in this call, from Fluxer's voice state store. */
export interface RelayRosterEntry {
	connectionId: string;
	userId: string;
	selfMute: boolean;
	selfVideo: boolean;
	selfStream: boolean;
}

export interface RelayFrameSource {
	track(stream: string): MediaStreamTrack;
	end(stream: string): void;
	liveStreams?(): ReadonlySet<string>;
}

export interface RelayVoiceDeps {
	host: RelayHostLike;
	frames: RelayFrameSource;
	/** The voice states in this call's channel (Fluxer's store). */
	roster(): ReadonlyArray<RelayRosterEntry>;
	subscribeRoster(listener: () => void): () => void;
	/** `setVoiceEngineV2ParticipantAudioLevelSpeaking` in Fluxer's app. */
	setSpeaking?(identity: string, speaking: boolean): void;
	/** What Rust is sending now (microphone open, camera, screen). */
	local?(): RelayLocalState;
}

export function relayTrackSid(connectionId: string, source: RelaySource): string {
	return `TR_${connectionId}_${source}`;
}

/** Fluxer's `buildVoiceParticipantIdentity`. */
export function relayParticipantIdentity(userId: string, connectionId: string): string {
	return `user_${userId}_${connectionId}`;
}

export function relayStreamKey(userId: string, source: 'camera' | 'screen_share'): string {
	return `${userId}:${source === 'camera' ? 'camera' : 'screen'}`;
}

class RelaySignalClient extends SignalClient {
	private connected = false;

	override get currentState(): SignalConnectionState {
		return this.connected ? SignalConnectionState.CONNECTED : SignalConnectionState.DISCONNECTED;
	}

	open(options: SignalOptions): void {
		this.connectOptions = options;
		this.connected = true;
	}

	override close(): Promise<void> {
		this.connected = false;
		return Promise.resolve();
	}

	// Which screen shares to decode reaches Rust through op 4's
	// viewer_stream_keys, so the subscription calls have nothing to do here.
	override sendUpdateSubscription(): Promise<void> {
		return Promise.resolve();
	}
	override sendUpdateTrackSettings(): void {}
	override sendMuteTrack(): Promise<void> {
		return Promise.resolve();
	}
	override sendUpdateLocalAudioTrack(): Promise<void> {
		return Promise.resolve();
	}
	override sendUpdateSubscriptionPermissions(): Promise<void> {
		return Promise.resolve();
	}
	override sendUpdateVideoLayers(): Promise<void> {
		return Promise.resolve();
	}
	override sendLeave(): Promise<void> {
		return Promise.resolve();
	}
}

/** Stands where livekit-client expects an RTCRtpSender: Rust sends, not the page. */
class RelaySender {
	readonly transport = null;
	constructor(public track: MediaStreamTrack | null) {}
	replaceTrack(track: MediaStreamTrack | null): Promise<void> {
		this.track = track;
		return Promise.resolve();
	}
	getParameters(): RTCRtpSendParameters {
		return {transactionId: '', encodings: [{}], codecs: [], headerExtensions: [], rtcp: {}};
	}
	setParameters(): Promise<void> {
		return Promise.resolve();
	}
	getStats(): Promise<RTCStatsReport> {
		return Promise.resolve(new Map() as unknown as RTCStatsReport);
	}
}

function receiverFor(track: MediaStreamTrack): RTCRtpReceiver {
	return {
		track,
		transport: null,
		jitterBufferTarget: null,
		getStats: () => Promise.resolve(new Map() as unknown as RTCStatsReport),
		getSynchronizationSources: () => [],
		getContributingSources: () => [],
		getParameters: () => ({codecs: [], headerExtensions: [], rtcp: {}}),
	} as unknown as RTCRtpReceiver;
}

interface PeerTrack {
	sid: string;
	muted: boolean;
}

interface Peer {
	connectionId: string;
	userId: string;
	identity: string;
	sid: string;
	version: number;
	tracks: Map<RelaySource, PeerTrack>;
	/** Video streams whose track is attached to this participant. */
	attached: Set<RelaySource>;
}

interface StreamEvent {
	type: 'stream';
	stream: string;
	userId: string;
	source: 'camera' | 'screen_share';
	active: boolean;
}

interface SpeakingEvent {
	type: 'speaking';
	users: ReadonlyArray<string>;
}

interface StateEvent {
	type: 'state';
	camera?: unknown;
	sharing?: unknown;
}

type OwnSource = 'camera' | 'screen_share';

const rooms = new WeakSet<Room>();

export class RelayVoiceEngine extends RTCEngine {
	private readonly signal = new RelaySignalClient();
	private lifecycle: 'new' | 'joined' | 'closed' = 'new';
	private room: Room | null = null;
	private disposers: Array<() => void> = [];
	private readonly peers = new Map<string, Peer>();
	/** Streams Rust is decoding now: `<user>:camera` / `<user>:screen`. */
	private readonly liveStreams = new Set<string>();
	private speaking = new Set<string>();
	/** What Rust says we send now (the `state` event), and our own tiles for it. */
	private ownWanted: Record<OwnSource, boolean> = {camera: false, screen_share: false};
	private readonly own = new Map<OwnSource, LocalTrackPublication>();

	constructor(
		options: InternalRoomOptions,
		private readonly target: RelayVoiceTarget,
		private readonly deps: RelayVoiceDeps,
	) {
		super(options);
		this.client = this.signal;
		this.pcManager = this.createTransportManager();
	}

	static markRoom(room: Room): void {
		rooms.add(room);
	}

	static isRelayRoom(room: Room | null | undefined): boolean {
		return room != null && rooms.has(room);
	}

	override get isClosed(): boolean {
		return this.lifecycle !== 'joined';
	}
	override get isNewlyCreated(): boolean {
		return this.lifecycle === 'new';
	}
	override get pendingReconnect(): boolean {
		return false;
	}
	override get serverVersion(): string | undefined {
		return undefined;
	}

	private get localSid(): string {
		return `PA_${this.target.connectionId}`;
	}

	override async join(_url: string, _token: string, opts: SignalOptions): ReturnType<RTCEngine['join']> {
		this.lifecycle = 'joined';
		this.signal.open(opts);
		const joinResponse = new JoinResponse({
			participant: new ParticipantInfo({
				sid: this.localSid,
				identity: relayParticipantIdentity(this.target.userId, this.target.connectionId),
				state: ParticipantInfo_State.ACTIVE,
				permission: new ParticipantPermission({canPublish: true, canSubscribe: true}),
			}),
			enabledPublishCodecs: [new Codec({mime: 'video/VP8'}), new Codec({mime: 'video/H264'})],
		});
		this.emit(EngineEvent.SignalConnected, joinResponse);
		return {joinResponse, serverInfo: {version: RELAY_VOICE_TOKEN}};
	}

	override async close(): Promise<void> {
		if (this.lifecycle === 'closed') return;
		this.lifecycle = 'closed';
		this.emit(EngineEvent.Closing);
		this.removeAllListeners();
		this.stop();
		await this.signal.close();
	}

	/** Called once the Room reports Connected (see RelayVoiceRoom). */
	start(room: Room): void {
		if (this.lifecycle !== 'joined' || this.room) return;
		this.room = room;
		for (const stream of this.deps.frames.liveStreams?.() ?? []) this.liveStreams.add(stream);
		const local = this.deps.local?.();
		this.ownWanted = {camera: local?.camera === true, screen_share: local?.sharing === true};
		this.disposers = [
			this.deps.subscribeRoster(this.syncRoster),
			this.deps.host.subscribe('call', this.onCallEvent),
		];
		this.syncRoster();
		this.syncOwn();
		// Ask Rust to re-announce active streams and re-post shared buffers if
		// decoding started before this room attached.
		void this.deps.host.call('call.state').catch(() => undefined);
	}

	override async createSender(track: LocalTrack, _opts: TrackPublishOptions): Promise<RTCRtpSender> {
		// The local preview is published so Fluxer shows our own tile; Rust
		// already sends the real video.
		return new RelaySender(track.mediaStreamTrack) as unknown as RTCRtpSender;
	}

	override async addTrack(req: AddTrackRequest): Promise<TrackInfo> {
		const source = Track.sourceFromProto(req.source);
		const relaySource = SOURCES.find((candidate) => TRACK_SOURCE[candidate] === source) ?? 'camera';
		return new TrackInfo({
			sid: relayTrackSid(this.target.connectionId, relaySource),
			type: req.type,
			source: req.source,
			name: req.name,
			muted: req.muted,
			width: req.width,
			height: req.height,
			stream: req.stream,
		});
	}

	override removeTrack(): boolean {
		return false;
	}
	override updateMuteStatus(): void {}
	override negotiate(): Promise<void> {
		return Promise.resolve();
	}
	override waitForPCInitialConnection(): Promise<void> {
		return Promise.resolve();
	}
	override verifyTransport(): boolean {
		return !this.isClosed;
	}
	override sendDataPacket(): Promise<void> {
		return Promise.resolve();
	}

	private readonly onCallEvent = (value: unknown): void => {
		const event = value as {type?: unknown};
		if (event?.type === 'stream') this.onStream(value as StreamEvent);
		if (event?.type === 'speaking') this.onSpeaking(value as SpeakingEvent);
		if (event?.type === 'state') this.onState(value as StateEvent);
	};

	private onState(event: StateEvent): void {
		this.ownWanted = {camera: event.camera === true, screen_share: event.sharing === true};
		this.syncOwn();
	}

	private onStream(event: StreamEvent): void {
		if (event.userId === this.target.userId) {
			// Our own camera or screen: Rust's preview of what it sends. The
			// tile follows Rust's state, not the frames: a still screen sends
			// no new frames for a while, and that must not end the share.
			if (event.active) this.liveStreams.add(event.stream);
			else this.liveStreams.delete(event.stream);
			return;
		}
		if (event.active) {
			this.liveStreams.add(event.stream);
		} else {
			this.liveStreams.delete(event.stream);
			for (const peer of this.peers.values()) {
				if (peer.userId === event.userId && peer.attached.delete(event.source)) {
					this.participant(peer)?.getTrackPublicationBySid(relayTrackSid(peer.connectionId, event.source))?.setTrack(undefined);
				}
			}
			this.deps.frames.end(event.stream);
		}
		this.syncRoster();
	}

	private onSpeaking(event: SpeakingEvent): void {
		const users = new Set(event.users);
		const speakers: Array<SpeakerInfo> = [];
		if (users.has(this.target.userId)) speakers.push(new SpeakerInfo({sid: this.localSid, level: 1, active: true}));
		for (const peer of this.peers.values()) {
			if (users.has(peer.userId)) speakers.push(new SpeakerInfo({sid: peer.sid, level: 1, active: true}));
		}
		const identities = new Set<string>();
		if (users.has(this.target.userId)) identities.add(relayParticipantIdentity(this.target.userId, this.target.connectionId));
		for (const peer of this.peers.values()) if (users.has(peer.userId)) identities.add(peer.identity);
		for (const identity of identities) if (!this.speaking.has(identity)) this.deps.setSpeaking?.(identity, true);
		for (const identity of this.speaking) if (!identities.has(identity)) this.deps.setSpeaking?.(identity, false);
		this.speaking = identities;
		this.emit(EngineEvent.ActiveSpeakersUpdate, speakers);
	}

	private participant(peer: Peer): RemoteParticipant | undefined {
		return this.room?.remoteParticipants.get(peer.identity);
	}

	private wanted(entry: RelayRosterEntry): Map<RelaySource, PeerTrack> {
		const tracks = new Map<RelaySource, PeerTrack>();
		tracks.set('microphone', {sid: relayTrackSid(entry.connectionId, 'microphone'), muted: entry.selfMute});
		for (const source of ['camera', 'screen_share'] as const) {
			const flagged = source === 'camera' ? entry.selfVideo : entry.selfStream;
			if (flagged || this.liveStreams.has(relayStreamKey(entry.userId, source))) {
				tracks.set(source, {sid: relayTrackSid(entry.connectionId, source), muted: false});
			}
		}
		return tracks;
	}

	private readonly syncRoster = (): void => {
		if (!this.room) return;
		const roster = new Map<string, RelayRosterEntry>();
		for (const entry of this.deps.roster()) {
			if (entry.connectionId !== this.target.connectionId) roster.set(entry.connectionId, entry);
		}
		for (const peer of Array.from(this.peers.values())) {
			if (!roster.has(peer.connectionId)) {
				this.peers.delete(peer.connectionId);
				this.emitInfo(peer, ParticipantInfo_State.DISCONNECTED);
			}
		}
		// A user's video belongs to that user's first connection in the call
		// (Rust names streams by user).
		const videoOwner = new Map<string, string>();
		for (const entry of roster.values()) if (!videoOwner.has(entry.userId)) videoOwner.set(entry.userId, entry.connectionId);
		for (const entry of roster.values()) {
			const tracks = this.wanted(entry);
			if (videoOwner.get(entry.userId) !== entry.connectionId) {
				tracks.delete('camera');
				tracks.delete('screen_share');
			}
			let peer = this.peers.get(entry.connectionId);
			const changed = !peer || !sameTracks(peer.tracks, tracks);
			if (!peer) {
				peer = {
					connectionId: entry.connectionId,
					userId: entry.userId,
					identity: relayParticipantIdentity(entry.userId, entry.connectionId),
					sid: `PA_${entry.connectionId}`,
					version: 0,
					tracks,
					attached: new Set(),
				};
				this.peers.set(entry.connectionId, peer);
			}
			peer.tracks = tracks;
			if (changed) this.emitInfo(peer, ParticipantInfo_State.ACTIVE);
			this.attachVideo(peer);
		}
	};

	private attachVideo(peer: Peer): void {
		const participant = this.participant(peer);
		if (!participant) return;
		for (const source of ['camera', 'screen_share'] as const) {
			const stream = relayStreamKey(peer.userId, source);
			const info = peer.tracks.get(source);
			if (!info || !this.liveStreams.has(stream) || peer.attached.has(source)) continue;
			const track = this.deps.frames.track(stream);
			participant.addSubscribedMediaTrack(track, info.sid, new MediaStream([track]), receiverFor(track));
			peer.attached.add(source);
		}
	}

	/**
	 * Our own camera and screen share as local publications, so Fluxer shows
	 * our own tiles (Discord shows your own stream too). The pictures are
	 * Rust's preview of what it sends; nothing is sent from the page.
	 */
	private syncOwn(): void {
		const participant = this.room?.localParticipant;
		if (!participant) return;
		for (const source of ['camera', 'screen_share'] as const) {
			const publication = this.own.get(source);
			if (this.ownWanted[source] && !publication) this.publishOwn(participant, source);
			else if (!this.ownWanted[source] && publication) this.unpublishOwn(participant, source, publication);
		}
	}

	private publishOwn(participant: LocalParticipant, source: OwnSource): void {
		const stream = relayStreamKey(this.target.userId, source);
		const track = new LocalVideoTrack(this.deps.frames.track(stream), undefined, true);
		track.source = TRACK_SOURCE[source];
		const info = new TrackInfo({
			sid: relayTrackSid(this.target.connectionId, source),
			type: Track.kindToProto(Track.Kind.Video),
			source: Track.sourceToProto(TRACK_SOURCE[source]),
			name: source,
		});
		const publication = new LocalTrackPublication(Track.Kind.Video, info, track);
		track.sid = info.sid;
		this.own.set(source, publication);
		participant.addTrackPublication(publication);
		participant.emit(ParticipantEvent.LocalTrackPublished, publication);
	}

	private unpublishOwn(participant: LocalParticipant, source: OwnSource, publication: LocalTrackPublication): void {
		this.own.delete(source);
		participant.trackPublications.delete(publication.trackSid);
		participant.videoTrackPublications.delete(publication.trackSid);
		participant.emit(ParticipantEvent.LocalTrackUnpublished, publication);
		const track = publication.track;
		publication.setTrack(undefined);
		track?.stop();
		this.deps.frames.end(relayStreamKey(this.target.userId, source));
	}

	private emitInfo(peer: Peer, state: ParticipantInfo_State): void {
		peer.version += 1;
		const info = new ParticipantInfo({
			sid: peer.sid,
			identity: peer.identity,
			state,
			version: peer.version,
			permission: new ParticipantPermission({canPublish: true, canSubscribe: true}),
			tracks: Array.from(peer.tracks.entries()).map(
				([source, track]) =>
					new TrackInfo({
						sid: track.sid,
						type: Track.kindToProto(TRACK_KIND[source]),
						source: Track.sourceToProto(TRACK_SOURCE[source]),
						muted: track.muted,
					}),
			),
		});
		this.emit(EngineEvent.ParticipantUpdate, [info]);
	}

	private stop(): void {
		for (const dispose of this.disposers.splice(0)) dispose();
		const local = this.room?.localParticipant;
		for (const [source, publication] of Array.from(this.own)) {
			if (local) this.unpublishOwn(local, source, publication);
		}
		this.own.clear();
		this.ownWanted = {camera: false, screen_share: false};
		for (const identity of this.speaking) this.deps.setSpeaking?.(identity, false);
		this.speaking.clear();
		for (const stream of this.liveStreams) this.deps.frames.end(stream);
		this.liveStreams.clear();
		this.peers.clear();
		this.room = null;
	}

	private createTransportManager(): PCTransportManager {
		const isClosed = () => this.isClosed;
		return {
			publisher: {
				getStats: () => Promise.resolve(new Map() as unknown as RTCStatsReport),
				getTransceivers: () => [],
				setTrackCodecBitrate: () => undefined,
				removeTrack: () => undefined,
			},
			mode: 'publisher-only',
			get currentState() {
				return isClosed() ? PCTransportState.CLOSED : PCTransportState.CONNECTED;
			},
		} as unknown as PCTransportManager;
	}
}

function sameTracks(a: ReadonlyMap<RelaySource, PeerTrack>, b: ReadonlyMap<RelaySource, PeerTrack>): boolean {
	if (a.size !== b.size) return false;
	for (const [source, track] of a) {
		const other = b.get(source);
		if (!other || other.sid !== track.sid || other.muted !== track.muted) return false;
	}
	return true;
}
