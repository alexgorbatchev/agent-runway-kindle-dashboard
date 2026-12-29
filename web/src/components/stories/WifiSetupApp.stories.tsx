import { DensityProvider, ThemeProvider } from "@alexgorbatchev/shadcn";
import type { Meta, StoryObj } from "@storybook/react";
import { expect, userEvent } from "storybook/test";
import { WifiSetupApp } from "../WifiSetupApp";
import { fixture_portalStatus, fixture_portalStatusWithError } from "./fixtures";

const meta: Meta<typeof WifiSetupApp> = {
  component: WifiSetupApp,
  title: "agent-runway-kindle-portal/components/WifiSetupApp",
  decorators: [
    (Story) => (
      <ThemeProvider defaultTheme="system">
        <DensityProvider density="comfortable" touchOnMobile>
          <Story />
        </DensityProvider>
      </ThemeProvider>
    ),
  ],
};

export default meta;

type Story = StoryObj<typeof WifiSetupApp>;

export const Default: Story = {
  args: {
    initialStatus: fixture_portalStatus,
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("heading", { name: "Kindle Wi-Fi Setup" })).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: /Studio-WiFi/i }));
    await expect(canvas.getByLabelText("Network name (SSID)")).toHaveValue("Studio-WiFi");
  },
};

export const ConnectionFailed: Story = {
  args: {
    initialStatus: fixture_portalStatusWithError,
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByText("Could not connect to Studio-WiFi.")).toBeVisible();
    await expect(canvas.getByLabelText("Network name (SSID)")).toHaveValue("Studio-WiFi");
    await expect(canvas.getByText("Re-enter the password for Studio-WiFi.")).toBeVisible();
  },
};
