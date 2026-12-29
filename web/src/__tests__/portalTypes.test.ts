import { describe, expect, it } from "bun:test";
import { formatTimeoutMinutes, signalLabel, signalPercent, validateConnectInput } from "../portalTypes";

describe("signal helpers", () => {
  it("computes clamped percentages and strength labels", () => {
    expect(signalPercent(5, 5)).toBe(100);
    expect(signalPercent(3, 5)).toBe(60);
    expect(signalPercent(0, 0)).toBe(0);
    expect(signalPercent(7, 5)).toBe(100);

    expect(signalLabel(5, 5)).toBe("Strong");
    expect(signalLabel(3, 5)).toBe("Good");
    expect(signalLabel(2, 5)).toBe("Fair");
    expect(signalLabel(1, 5)).toBe("Weak");
  });
});

describe("validateConnectInput", () => {
  it("rejects empty and overly long SSIDs", () => {
    expect(validateConnectInput("   ", "password123", true)).toContain("network name");
    expect(validateConnectInput("a".repeat(33), "password123", true)).toContain("32 characters");
  });

  it("validates WPA2 password lengths while allowing open or pre-saved networks", () => {
    expect(validateConnectInput("OfficeWiFi", "short", true)).toContain("8 and 63");
    expect(validateConnectInput("OfficeWiFi", "a".repeat(64), true)).toContain("8 and 63");
    expect(validateConnectInput("OfficeWiFi", "validpass123", true)).toBeNull();
    expect(validateConnectInput("OfficeWiFi", "", true)).toBeNull();
    expect(validateConnectInput("CoffeeGuest", "", false)).toBeNull();
  });
});

describe("formatTimeoutMinutes", () => {
  it("formats singular, plural, and expired timeouts", () => {
    expect(formatTimeoutMinutes(0)).toBe("shortly");
    expect(formatTimeoutMinutes(45)).toBe("1 minute");
    expect(formatTimeoutMinutes(300)).toBe("5 minutes");
  });
});
