export type ObservedPeer = {
  mac: string; name: string | null; linkLocalAddress: string; version: number | null;
  deviceClass: number | null; channels: number[] | null; syncMaster: string | null;
  awCounter: number | null; rssi: number | null; actionFrames: number;
  lastSeenUs: number; airDropServiceVerified: boolean;
};
export type ObservedService = { instance: string; host: string; address: string; port: number; flags: number; identityVerified: boolean };
export type Observations = { peers: ObservedPeer[]; services: ObservedService[] };
export type PcapInterface = { name: string; description: string; rfmonCapability: string; packetInjectionApiPresent: boolean; awdlTxImplementation: string };
export type CaptureReport = Observations & {
  interface: string; linkType: number; linkDescription: string; packets: number; bytes: number;
  malformedFrames: number; awdlActionFrames: number; awdlIpv6Packets: number;
  awdlVerified: boolean; elapsedMs: number; cancelled: boolean; observations: string[];
  parseErrors: string[]; stopReason: string | null;
};
export type DiscoverySnapshot = {
  sessionId: string | null; phase: 'idle' | 'starting' | 'running' | 'stopping' | 'completed' | 'stopped' | 'failed';
  linkState: 'not_tested' | 'capture_unavailable' | 'no_devices_observed' | 'awdl_activity_no_link';
  interface: string | null; startedAtMs: number | null; requestedSeconds: number;
  applePreparedByUser: boolean; capture: CaptureReport | null; txImplementation: string;
  txVerified: boolean; ipLinkImplemented: boolean; syncState: string; transportReady: boolean;
  transferState: string; lastError: string | null; diagnostic: unknown; preflight?: unknown;
  logs: { sequence: number; elapsedMs: number; level: string; kind: string; message: string; data: unknown }[];
  droppedLogs: number;
};
