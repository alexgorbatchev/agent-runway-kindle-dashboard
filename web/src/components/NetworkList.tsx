import {
  Badge,
  Item,
  ItemActions,
  ItemContent,
  ItemDescription,
  ItemGroup,
  ItemMedia,
  ItemTitle,
  Text,
} from "@alexgorbatchev/shadcn";
import { LockIcon, WifiIcon } from "lucide-react";
import type { ReactElement } from "react";
import { signalLabel, type IScannedNetwork } from "../portalTypes";

export interface INetworkListProps {
  readonly networks: readonly IScannedNetwork[];
  readonly selectedSsid: string;
  readonly onSelect: (network: IScannedNetwork) => void;
}

export function NetworkList({ networks, selectedSsid, onSelect }: INetworkListProps): ReactElement {
  if (networks.length === 0) {
    return (
      <div data-testid="NetworkList">
        <Text tone="muted">
          No nearby networks were captured before setup mode started. Enter a network name below.
        </Text>
      </div>
    );
  }

  return (
    <ItemGroup data-testid="NetworkList" aria-label="Nearby Wi-Fi networks">
      {networks.map((network) => {
        const isSelected = selectedSsid === network.ssid;
        const securityText = network.secured ? "WPA/WPA2" : "Open";
        const strength = signalLabel(network.signal, network.signalMax);

        return (
          <div key={network.ssid} role="listitem">
            <Item
              size="sm"
              variant="outline"
              aria-current={isSelected ? "true" : undefined}
              render={<button type="button" onClick={() => onSelect(network)} />}
            >
              <ItemMedia variant="icon" aria-hidden="true">
                <WifiIcon />
              </ItemMedia>
              <ItemContent>
                <ItemTitle truncate>{network.ssid}</ItemTitle>
                <ItemDescription>
                  {strength} · {securityText}
                </ItemDescription>
              </ItemContent>
              <ItemActions>
                {network.known ? <Badge variant="secondary">Saved</Badge> : null}
                {network.secured ? <LockIcon aria-label="Secured network" size={16} /> : null}
              </ItemActions>
            </Item>
          </div>
        );
      })}
    </ItemGroup>
  );
}
