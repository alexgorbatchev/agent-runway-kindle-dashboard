import type { IPortalStatus, IScannedNetwork } from "../../portalTypes";

export const fixture_scannedNetworks: readonly IScannedNetwork[] = [
  { ssid: "Studio-WiFi", signal: 5, signalMax: 5, secured: true, known: false },
  { ssid: "Home-Mesh", signal: 4, signalMax: 5, secured: true, known: true },
  { ssid: "Cafe-Guest", signal: 2, signalMax: 5, secured: false, known: false },
];

export const fixture_portalStatus: IPortalStatus = {
  hotspotSsid: "Kindle-Runway-Setup",
  portalUrl: "http://192.168.4.1/",
  timeoutSecs: 300,
  networks: fixture_scannedNetworks,
  savedNetworks: ["Home-Mesh", "Workshop-2G"],
  lastError: null,
};

export const fixture_portalStatusWithError: IPortalStatus = {
  ...fixture_portalStatus,
  lastError: {
    ssid: "Studio-WiFi",
    message: "Check the Wi-Fi password and try again.",
  },
};
