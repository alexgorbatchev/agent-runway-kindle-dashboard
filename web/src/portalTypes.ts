export interface IScannedNetwork {
  readonly ssid: string;
  readonly signal: number;
  readonly signalMax: number;
  readonly secured: boolean;
  readonly known: boolean;
}

export interface ILastConnectionError {
  readonly ssid: string;
  readonly message: string;
}

export interface IPortalStatus {
  readonly hotspotSsid: string;
  readonly portalUrl: string;
  readonly timeoutSecs: number;
  readonly networks: readonly IScannedNetwork[];
  readonly savedNetworks: readonly string[];
  readonly lastError: ILastConnectionError | null;
}

export interface IConnectPayload {
  readonly ssid: string;
  readonly password: string;
  readonly secured: boolean;
}

export interface IActionResponse {
  readonly ok: boolean;
  readonly message: string;
}

export function signalPercent(signal: number, signalMax: number): number {
  if (signalMax <= 0) {
    return 0;
  }
  const ratio = Math.max(0, Math.min(1, signal / signalMax));
  return Math.round(ratio * 100);
}

export function signalLabel(signal: number, signalMax: number): string {
  const pct = signalPercent(signal, signalMax);
  if (pct >= 80) {
    return "Strong";
  }
  if (pct >= 50) {
    return "Good";
  }
  if (pct >= 25) {
    return "Fair";
  }
  return "Weak";
}

export function validateConnectInput(ssid: string, password: string, secured: boolean): string | null {
  const trimmedSsid = ssid.trim();
  if (trimmedSsid.length === 0) {
    return "Enter or select a Wi-Fi network name.";
  }
  if (trimmedSsid.length > 32) {
    return "Wi-Fi network names must be 32 characters or fewer.";
  }
  if (secured && password.length > 0 && (password.length < 8 || password.length > 63)) {
    return "WPA2 passwords must be between 8 and 63 characters.";
  }
  return null;
}

export function formatTimeoutMinutes(timeoutSecs: number): string {
  if (timeoutSecs <= 0) {
    return "shortly";
  }
  const minutes = Math.ceil(timeoutSecs / 60);
  return minutes === 1 ? "1 minute" : `${minutes} minutes`;
}
