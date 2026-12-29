import { DensityProvider, ThemeProvider } from "@alexgorbatchev/shadcn";
import type { Meta, StoryObj } from "@storybook/react";
import { expect, userEvent } from "storybook/test";
import { WifiSetupApp } from "../WifiSetupApp";
import { fixture_portalStatus } from "./fixtures";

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

const Default: Story = {
  args: {
    initialStatus: fixture_portalStatus,
  },
  play: async ({ canvas }) => {
    await expect(canvas.getByRole("heading", { name: "Kindle Wi-Fi Setup" })).toBeVisible();
    await userEvent.click(canvas.getByRole("button", { name: /Studio-WiFi/i }));
    await expect(canvas.getByLabelText("Network name (SSID)")).toHaveValue("Studio-WiFi");
  },
};

export { Default as WifiSetupApp };
