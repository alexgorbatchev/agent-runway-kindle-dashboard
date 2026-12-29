import type { Meta, StoryObj } from "@storybook/react";
import { expect, fn } from "storybook/test";
import { NetworkList } from "../NetworkList";
import { fixture_scannedNetworks } from "./fixtures";

const meta: Meta<typeof NetworkList> = {
  component: NetworkList,
  title: "agent-runway-kindle-portal/components/NetworkList",
};

export default meta;

type Story = StoryObj<typeof NetworkList>;

export const Default: Story = {
  args: {
    networks: fixture_scannedNetworks,
    selectedSsid: "Studio-WiFi",
    onSelect: fn(),
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("Studio-WiFi")).toBeVisible();
    await expect(canvas.getByText("Saved")).toBeVisible();
  },
};

export const Empty: Story = {
  args: {
    networks: [],
    selectedSsid: "",
    onSelect: fn(),
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByText(/No nearby networks/i)).toBeVisible();
  },
};
