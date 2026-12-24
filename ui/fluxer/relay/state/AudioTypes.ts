// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Shapes of the `audio.*` answers. The Rust side is
// crates/relay-client/src/relay_web/audio.rs; field names are the serde
// names of Relay's AudioSettings, so saved profiles and the page agree.

export type TransmissionMode = 'voice_activation' | 'push_to_talk' | 'continuous';
export type LossRecoveryChoice = 'automatic' | 'always' | 'off';
export type LatencyModeChoice = 'automatic' | 'low_latency' | 'balanced' | 'custom';
export type ChainPresetChoice = 'off' | 'natural' | 'broadcast' | 'gaming' | 'custom';

export interface VoiceChainSettings {
	preset: ChainPresetChoice;
	high_pass: boolean;
	high_pass_hz: number;
	expander: boolean;
	expander_threshold_db: number;
	expander_ratio: number;
	expander_range_db: number;
	de_esser: boolean;
	de_esser_hz: number;
	de_esser_max_db: number;
	eq: boolean;
	eq_warmth_db: number;
	eq_mud_db: number;
	eq_presence_db: number;
	eq_air_db: number;
	compressor: boolean;
	compressor_threshold_db: number;
	compressor_ratio: number;
	compressor_attack_ms: number;
	compressor_release_ms: number;
	compressor_makeup_db: number;
	limiter: boolean;
	limiter_ceiling_db: number;
}

/** Relay's AudioSettings as JSON. Unknown future fields pass through. */
export interface AudioSettings {
	input_device: string | null;
	output_device: string | null;
	microphone_gain: number;
	playback_volume: number;
	transmission: TransmissionMode;
	activation_threshold: number;
	automatic_sensitivity: boolean | null;
	automatic_microphone_volume: boolean;
	automatic_volume_model: string;
	compare_silero_vad: boolean;
	activation_hold_ms: number;
	activation_attack_ms: number;
	activation_release_ms: number;
	preserve_speech_start: boolean;
	bitrate_kbps: number;
	direct_voice_enabled: boolean;
	local_voice_gateways: boolean;
	low_latency_device: boolean;
	overlay_enabled: boolean;
	overlay_x: number;
	overlay_y: number;
	ducking_enabled: boolean;
	ducking_volume: number;
	priority_enabled: boolean;
	priority_volume: number;
	whisper_enabled: boolean;
	tcp_fallback_enabled: boolean;
	voice_qos: boolean;
	jitter_ms: number;
	adaptive_jitter: boolean;
	noise_suppression: boolean;
	noise_model: string;
	noise_strength: string;
	removed_noise_model: string | null;
	echo_cancellation: boolean;
	echo_delay_ms: number;
	sounds_enabled: boolean;
	sound_volume: number;
	push_to_talk_release_ms: number;
	voice_chain: VoiceChainSettings;
	level_voices: boolean;
	clean_incoming: boolean;
	[field: string]: unknown;
}

export interface AudioChoices {
	loss_recovery: LossRecoveryChoice;
	latency_mode: LatencyModeChoice;
	packet_samples: 120 | 240 | 480 | 960;
	automatic_packets: boolean;
	block_ms: number;
	filter_ms: number;
	automatic_sensitivity: boolean;
	chain_preset: ChainPresetChoice;
	/** A noise model's serde name, or 'none'. */
	noise: string;
}

export interface DelayPart {
	name: string;
	ms?: number | null;
	min_ms?: number;
	max_ms?: number;
}

export interface DelayEstimate {
	label: string;
	total: {low_ms: number; high_ms: number} | null;
	parts: Array<DelayPart>;
	output_period_measured: boolean;
}

export interface AudioSnapshot {
	saved: AudioSettings;
	draft: AudioSettings;
	dirty: boolean;
	choices: AudioChoices;
	delay: DelayEstimate;
}

export interface CatalogOption<V = string> {
	value: V;
	label: string;
	description?: string;
}

export interface NoiseModelOption extends CatalogOption {
	delay_ms: number;
	recommended: boolean;
}

export interface ChainSlider {
	field: keyof VoiceChainSettings;
	label: string;
	description: string;
	min: number;
	max: number;
	unit: string;
}

export interface ChainStage {
	id: string;
	label: string;
	description: string;
	switch: keyof VoiceChainSettings;
	sliders: Array<ChainSlider>;
}

export interface AudioCatalog {
	transmission: Array<CatalogOption<TransmissionMode>>;
	noise: {
		simple: Array<CatalogOption>;
		models: Array<NoiseModelOption>;
		compare_help: string;
		fairness_help: string;
	};
	noise_strength: Array<CatalogOption>;
	automatic_volume_models: Array<CatalogOption>;
	latency_modes: Array<CatalogOption<LatencyModeChoice> & {min_ms?: number; max_ms?: number; step_ms?: number}>;
	latency_help: string;
	packet_lengths: Array<CatalogOption<number>>;
	packet_help: string;
	loss_recovery: Array<CatalogOption<LossRecoveryChoice>>;
	chain_presets: Array<CatalogOption<ChainPresetChoice>>;
	chain_stages: Array<ChainStage>;
	/** A new profile's values, for the sliders' reset buttons. */
	defaults: AudioSettings;
	limits: Record<string, [number, number]>;
}

/** `audio.live`: null without a call or Listen to Myself. */
export interface AudioLive {
	listening: boolean;
	/** Places on a meter from -60 to 0 dB, 0..1. */
	meter: {level: number; open_level: number | null; speaking: boolean} | null;
	/** Voice chain stages: how many dB each is turning down now. */
	chain_meters: Record<string, number> | null;
}

/** Live readings pushed on the `audio` topic while a page or call is open. */
export interface AudioLiveEvent {
	snapshot?: AudioSnapshot;
	/** Microphone level after processing, 0..1, and the gate's open level. */
	meter?: {level: number; open_level: number | null; speaking: boolean};
	/** Voice chain stages: how many dB each is turning down now. */
	chain_meters?: Record<string, number>;
	listening?: boolean;
	/** Measured voice round trip on the active route. */
	route?: {rtt_ms: number; incoming_loss_percent: number | null} | null;
}

export type AudioPatch = {
	settings?: Partial<Omit<AudioSettings, 'voice_chain'>> & {voice_chain?: Partial<VoiceChainSettings>};
	choices?: Partial<Omit<AudioChoices, 'packet_samples' | 'automatic_packets' | 'block_ms' | 'filter_ms'>> & {
		packet_samples?: 0 | AudioChoices['packet_samples'];
		headset_natural?: true;
	};
};
