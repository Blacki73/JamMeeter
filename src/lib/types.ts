/** Mirrors crates/lm-protocol (serde-renamed to camelCase at the IPC boundary). */

export type BusId = "A1" | "A2" | "B1" | "B2";
export const BUS_IDS: BusId[] = ["A1", "A2", "B1", "B2"];

export type StripKind = "virtual" | "hardware";

export interface GateParams {
  enabled: boolean;
  thresholdDb: number;
  attackMs: number;
  releaseMs: number;
  holdMs: number;
  /** How far the closed gate lowers the signal (dB, ≤ 0; −90 = silent). Default −24. */
  rangeDb?: number;
}

export interface CompParams {
  enabled: boolean;
  thresholdDb: number;
  ratio: number;
  attackMs: number;
  releaseMs: number;
  makeupDb: number;
}

export interface LimiterParams {
  enabled: boolean;
  thresholdDb: number;
  releaseMs: number;
}

export type EqBandKind = "low_shelf" | "peak" | "high_shelf";

export interface EqBand {
  kind: EqBandKind;
  freqHz: number;
  gainDb: number;
  q: number;
}

export interface EqParams {
  enabled: boolean;
  /** 15 bands: 0–3 and 8–14 = EQ panel (11), 4–7 = color pad. */
  bands: EqBand[];
  /** Gain before the bands, dB (−24…+12). */
  preampDb?: number;
}

/** Peak levels before the gate, after the gate and after gate + compressor (native GUI only). */
export interface DynamicsFrame {
  strip: StripId;
  /** dBFS, louder channel, one ~33 ms meter tick. */
  inputDb: number;
  gateDb: number;
  outputDb: number;
}

/** Live spectrum before/after a strip's EQ (native GUI only). */
export interface SpectrumFrame {
  strip: StripId;
  /** dBFS per point, 160 log-spaced points 20 Hz–20 kHz. */
  pre: number[];
  post: number[];
}

export interface StripState {
  id: number;
  kind: StripKind;
  label: string;
  /** Stable PipeWire identity (node.name) for hardware strips. */
  hwKey: string | null;
  /** Last known device description, kept while the device is off. */
  hwLabel?: string | null;
  online: boolean;
  gainDb: number;
  mute: boolean;
  solo: boolean;
  routes: Record<BusId, boolean>;
  gate: GateParams;
  comp: CompParams;
  eq: EqParams;
  /** Output sync (single-node engine). */
  sync?: boolean;
  /** Applied sync delay per bus, ms (runtime). */
  syncDelayMs?: Partial<Record<BusId, number>>;
  /** Applications playing into this virtual strip (runtime). */
  apps?: StripApp[];
  plugins?: PluginSlot[];
  fxBypass?: boolean;
  /** Runtime: latency of the running user plugins (ms); SYNC compensates it. */
  pluginLatencyMs?: number;
}

/** One application playing into a virtual strip. */
export interface StripApp {
  name: string;
  /** Transient PipeWire global ids of its playback streams. */
  streams: number[];
  /** Current linear volume of its streams (the loudest); absent while unknown. */
  volume?: number | null;
  /** Each stream on its own (opened group). */
  details?: AppStream[];
}

/** One playback stream of an application (e.g. one Firefox tab). */
export interface AppStream {
  id: number;
  /** `media.name` (Firefox: the page title). */
  title?: string | null;
  volume?: number | null;
}

export interface BusState {
  id: BusId;
  label: string;
  targetHwKey: string | null;
  /** Last known device description, kept while the device is off. */
  targetLabel?: string | null;
  online: boolean;
  gainDb: number;
  mute: boolean;
  limiter: LimiterParams;
  /** Latency correction in ms (output sync). */
  extraDelayMs?: number;
  /** Latency the device reports, ms (runtime). */
  deviceLatencyMs?: number | null;
}

export interface DeviceInfo {
  nodeName: string;
  description: string;
  mediaClass: string;
  serial: number;
  channels: number;
}

export interface AppState {
  strips: StripState[];
  buses: BusState[];
  devices: DeviceInfo[];
  profileName: string;
  /** True while linuxmeeter's System strip is the system default output. */
  takeDefaultOutput: boolean;
  /** Whether strips can be added/removed (single-node engine only). */
  canEditStrips?: boolean;
  /** Unclean shutdown with user plugins: all switched off until re-enabled. */
  pluginsSafeMode?: boolean;
  /** Names of all saved profiles (sorted); `profileName` is the active one. */
  profiles?: string[];
}

/** Processing load of one running user plugin (1.0 = as long as the audio lasts). */
export interface PluginLoad {
  strip: number;
  slot: number;
  load: number;
  /** Latency the plugin reports (ms); 0 when it reports none. */
  latencyMs?: number;
}

/** One batched meter update, ~30/s. Channel layout: [peakL, peakR, rmsL, rmsR] in dBFS. */
// ---- user plugins (LV2) -----------------------------------------------------

export type ParamKind = 'float' | 'log' | 'int' | 'toggle' | 'enum';

export interface ParamChoice {
  value: number;
  label: string;
}

export interface ParamInfo {
  symbol: string;
  name: string;
  min: number;
  max: number;
  default: number;
  kind: ParamKind;
  choices?: ParamChoice[];
  unit?: string | null;
}

export interface PluginSlot {
  slotId: number;
  uri: string;
  name: string;
  enabled: boolean;
  params?: Record<string, number>;
  missing?: boolean;
  /** Internal LV2 state of the plugin (Turtle, without port values). */
  state?: string;
}

export interface PluginInfo {
  uri: string;
  name: string;
  author?: string | null;
  class: string;
  compatible: boolean;
  reason?: string | null;
  params: ParamInfo[];
  reportsLatency?: boolean;
  ui?: boolean;
  /** Mono plugin (1 → 1): runs as two instances in a strip, one per channel. */
  mono?: boolean;
}

export interface MeterFrame {
  seq: number;
  /** Keyed by strip id order in AppState.strips. */
  strips: number[][];
  /** Keyed by bus order in AppState.buses. */
  buses: number[][];
}

export type MeterKey = `s:${number}` | `b:${BusId}`;
